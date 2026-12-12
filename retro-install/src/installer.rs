//! RetroOS Installer - Main installation logic

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{anyhow, Result};
use blake3;
use nix::mount::{mount, MsFlags, MntFlags};
use nix::unistd::{sync, Gid, Uid, chroot, pivot_root};
use tokio::fs;
use tokio::io::{AsyncBufReadExt, BufReader};

use crate::config::{InstallConfig, BootloaderConfig, BootloaderType, FilesystemType, PartitioningConfig, PartitionScheme, PartitionSpec, PartitionFlag, EncryptionConfig, NetworkConfig, UsersConfig, UserConfig, LocaleConfig, SecurityConfig};
use crate::partitioning::Partitioner;
use crate::bootloader::BootloaderInstaller;

/// Main installer
pub struct Installer {
    config: Arc<InstallConfig>,
    partitioner: Partitioner,
    bootloader: BootloaderInstaller,
    target_root: PathBuf,
    installed_packages: Vec<String>,
}

impl Installer {
    pub fn new(config: Arc<InstallConfig>, target_disk: &str) -> Result<Self> {
        let target_root = PathBuf::from("/mnt/retro-install");
        let partitioner = Partitioner::new(config.clone(), target_disk)?;
        let bootloader = BootloaderInstaller::new(config.clone(), &target_root)?;
        
        Ok(Self {
            config,
            partitioner,
            bootloader,
            target_root,
            installed_packages: Vec::new(),
        })
    }
    
    /// Run the complete installation
    pub async fn install(&mut self) -> Result<InstallResult> {
        tracing::info!("Starting RetroOS installation");
        
        // 1. Partition disk
        tracing::info!("Partitioning disk");
        self.partitioner.partition().await?;
        
        // 2. Mount filesystems
        tracing::info!("Mounting filesystems");
        self.mount_filesystems().await?;
        
        // 3. Install base system
        tracing::info!("Installing base system");
        self.install_base().await?;
        
        // 4. Configure system
        tracing::info!("Configuring system");
        self.configure_system().await?;
        
        // 5. Install bootloader
        tracing::info!("Installing bootloader");
        self.bootloader.install().await?;
        
        // 6. Create initramfs
        tracing::info!("Creating initramfs");
        self.create_initramfs().await?;
        
        // 7. Set up users
        tracing::info!("Setting up users");
        self.setup_users().await?;
        
        // 8. Configure network
        tracing::info!("Configuring network");
        self.configure_network().await?;
        
        // 9. Set locale/timezone
        tracing::info!("Setting locale and timezone");
        self.set_locale_timezone().await?;
        
        // 10. Apply security settings
        tracing::info!("Applying security settings");
        self.apply_security().await?;
        
        // 11. Unmount and sync
        tracing::info!("Finalizing installation");
        self.finalize().await?;
        
        Ok(InstallResult {
            success: true,
            target_disk: self.partitioner.target_disk.clone(),
            partitions: self.partitioner.partitions.clone(),
            installed_packages: self.installed_packages.clone(),
            duration: std::time::Duration::from_secs(0), // Would track actual time
        })
    }
    
    async fn mount_filesystems(&mut self) -> Result<()> {
        fs::create_dir_all(&self.target_root).await?;
        
        // Mount root partition
        let root_part = self.partitioner.get_partition("/")?;
        self.mount_partition(&root_part, &self.target_root, false).await?;
        
        // Mount other partitions
        for partition in &self.partitioner.partitions {
            if partition.mountpoint != "/" && partition.mountpoint != "swap" && partition.mountpoint != "esp" {
                let mount_point = self.target_root.join(partition.mountpoint.strip_prefix("/").unwrap_or(&partition.mountpoint));
                fs::create_dir_all(&mount_point).await?;
                self.mount_partition(partition, &mount_point, false).await?;
            }
        }
        
        // Mount ESP
        if let Some(esp) = self.partitioner.get_partition("esp") {
            let esp_mount = self.target_root.join("boot/efi");
            fs::create_dir_all(&esp_mount).await?;
            self.mount_partition(&esp, &esp_mount, false).await?;
        }
        
        // Mount virtual filesystems
        self.mount_virtual_fs().await?;
        
        Ok(())
    }
    
    async fn mount_partition(&self, partition: &PartitionInfo, mount_point: &Path, read_only: bool) -> Result<()> {
        let mut flags = MsFlags::empty();
        if read_only {
            flags |= MsFlags::MS_RDONLY;
        }
        
        let fs_type = match partition.filesystem {
            FilesystemType::Btrfs => "btrfs",
            FilesystemType::Ext4 => "ext4",
            FilesystemType::Xfs => "xfs",
            FilesystemType::F2fs => "f2fs",
            FilesystemType::Zfs => "zfs",
        };
        
        let options = if partition.filesystem == FilesystemType::Btrfs {
            "compress=zstd,noatime"
        } else {
            "defaults,noatime"
        };
        
        mount(
            Some(&partition.device),
            mount_point,
            Some(fs_type),
            flags,
            Some(options),
        )?;
        
        // Create btrfs subvolumes if needed
        if partition.filesystem == FilesystemType::Btrfs && partition.mountpoint == "/" {
            self.create_btrfs_subvolumes(mount_point).await?;
        }
        
        Ok(())
    }
    
    async fn create_btrfs_subvolumes(&self, root: &Path) -> Result<()> {
        for subvol in &self.config.partitioning.btrfs_subvolumes {
            let path = root.join(subvol.path.strip_prefix("/").unwrap_or(&subvol.path));
            if !path.exists() {
                Command::new("btrfs")
                    .args(["subvolume", "create", path.to_str().unwrap()])
                    .output()?;
            }
        }
        Ok(())
    }
    
    async fn mount_virtual_fs(&self) -> Result<()> {
        // proc
        mount(
            Some("proc"),
            self.target_root.join("proc"),
            Some("proc"),
            MsFlags::MS_NOSUID | MsFlags::MS_NOEXEC | MsFlags::MS_NODEV,
            None::<&str>,
        )?;
        
        // sys
        mount(
            Some("sysfs"),
            self.target_root.join("sys"),
            Some("sysfs"),
            MsFlags::MS_NOSUID | MsFlags::MS_NOEXEC | MsFlags::MS_NODEV,
            None::<&str>,
        )?;
        
        // dev
        mount(
            Some("devtmpfs"),
            self.target_root.join("dev"),
            Some("devtmpfs"),
            MsFlags::MS_NOSUID | MsFlags::MS_NOEXEC,
            Some("mode=0755"),
        )?;
        
        // dev/pts
        fs::create_dir_all(self.target_root.join("dev/pts")).await?;
        mount(
            Some("devpts"),
            self.target_root.join("dev/pts"),
            Some("devpts"),
            MsFlags::MS_NOSUID | MsFlags::MS_NOEXEC,
            Some("gid=5,mode=0620"),
        )?;
        
        // run
        mount(
            Some("tmpfs"),
            self.target_root.join("run"),
            Some("tmpfs"),
            MsFlags::MS_NOSUID | MsFlags::MS_NODEV,
            Some("mode=0755"),
        )?;
        
        Ok(())
    }
    
    async fn install_base(&mut self) -> Result<()> {
        let packages = self.config.packages.base_packages.clone();
        packages.extend(self.config.packages.extra_packages.clone());
        packages.extend(self.config.packages.package_groups.clone());
        
        // Remove excluded packages
        let packages: Vec<String> = packages.into_iter()
            .filter(|p| !self.config.packages.exclude_packages.contains(p))
            .collect();
        
        // In a real implementation, this would use retro-pkg to install packages
        // For now, simulate with pacstrap or similar
        let mut cmd = Command::new("pacstrap");
        cmd.args(["-K", self.target_root.to_str().unwrap()]);
        cmd.args(&packages);
        
        let output = cmd.output()?;
        if !output.status.success() {
            return Err(anyhow!("Base installation failed: {}", String::from_utf8_lossy(&output.stderr)));
        }
        
        self.installed_packages = packages;
        Ok(())
    }
    
    async fn configure_system(&self) -> Result<()> {
        // Generate fstab
        self.generate_fstab().await?;
        
        // Generate locale.gen
        self.generate_locale_gen().await?;
        
        // Generate mkinitcpio.conf
        self.generate_mkinitcpio().await?;
        
        // Generate pacman.conf
        self.generate_pacman_conf().await?;
        
        // Generate hostname
        fs::write(self.target_root.join("etc/hostname"), &self.config.network.hostname).await?;
        
        // Generate hosts
        let hosts = format!(
            "127.0.0.1\tlocalhost\n::1\t\tlocalhost\n127.0.1.1\t{}\n",
            self.config.network.hostname
        );
        fs::write(self.target_root.join("etc/hosts"), hosts).await?;
        
        // Generate vconsole.conf
        let vconsole = format!("KEYMAP={}\nFONT=\n", self.config.locale.keymap);
        fs::write(self.target_root.join("etc/vconsole.conf"), vconsole).await?;
        
        // Generate locale.conf
        let locale_conf = format!("LANG={}\n", self.config.locale.locale);
        fs::write(self.target_root.join("etc/locale.conf"), locale_conf).await?;
        
        // Generate timezone
        let tz_path = format!("/usr/share/zoneinfo/{}", self.config.locale.timezone);
        if Path::new(&tz_path).exists() {
            let _ = fs::remove_file(self.target_root.join("etc/localtime")).await;
            std::os::unix::fs::symlink(&tz_path, self.target_root.join("etc/localtime"))?;
        }
        
        Ok(())
    }
    
    async fn generate_fstab(&self) -> Result<()> {
        let mut fstab = String::from("# Static information about the filesystems\n");
        fstab.push_str("# <file system> <dir> <type> <options> <dump> <pass>\n\n");
        
        for partition in &self.partitioner.partitions {
            if partition.mountpoint == "swap" {
                fstab.push_str(&format!(
                    "{} none swap defaults 0 0\n",
                    partition.uuid.as_ref().unwrap_or(&partition.device)
                ));
            } else if partition.mountpoint != "esp" {
                let fs_type = match partition.filesystem {
                    FilesystemType::Btrfs => "btrfs",
                    FilesystemType::Ext4 => "ext4",
                    FilesystemType::Xfs => "xfs",
                    FilesystemType::F2fs => "f2fs",
                    FilesystemType::Zfs => "zfs",
                };
                
                let options = if partition.filesystem == FilesystemType::Btrfs {
                    "rw,noatime,compress=zstd:3"
                } else {
                    "rw,noatime"
                };
                
                let mountpoint = if partition.mountpoint == "/" { "/" } else { &partition.mountpoint };
                let pass = if partition.mountpoint == "/" { "1" } else { "2" };
                
                fstab.push_str(&format!(
                    "{} {} {} {} 0 {}\n",
                    partition.uuid.as_ref().unwrap_or(&partition.device),
                    mountpoint,
                    fs_type,
                    options,
                    pass
                ));
            }
        }
        
        // ESP
        if let Some(esp) = self.partitioner.get_partition("esp") {
            fstab.push_str(&format!(
                "{} /boot/efi vfat rw,relatime,fmask=0022,dmask=0022,codepage=437,iocharset=ascii,shortname=mixed,utf8,errors=remount-ro 0 2\n",
                esp.uuid.as_ref().unwrap_or(&esp.device)
            ));
        }
        
        fs::write(self.target_root.join("etc/fstab"), fstab).await?;
        Ok(())
    }
    
    async fn generate_locale_gen(&self) -> Result<()> {
        let locale_gen = format!(
            "# Generated by retro-install\n{} UTF-8\n",
            self.config.locale.locale
        );
        fs::write(self.target_root.join("etc/locale.gen"), locale_gen).await?;
        
        // Run locale-gen in chroot
        self.chroot_command(&["locale-gen"]).await?;
        Ok(())
    }
    
    async fn generate_mkinitcpio(&self) -> Result<()> {
        let mut hooks = vec![
            "base", "udev", "autodetect", "modconf", "block",
        ];
        
        if self.config.partitioning.encrypt {
            hooks.push("encrypt");
        }
        
        if self.config.partitioning.filesystem == FilesystemType::Btrfs {
            hooks.push("btrfs");
        }
        
        hooks.extend(vec!["filesystems", "keyboard", "fsck"]);
        
        let mkinitcpio = format!(
            r#"MODULES=()
BINARIES=()
FILES=()
HOOKS=({})
COMPRESSION="zstd"
COMPRESSION_OPTIONS=(-T0)
"#,
            hooks.join(" ")
        );
        
        fs::write(self.target_root.join("etc/mkinitcpio.conf"), mkinitcpio).await?;
        
        // Run mkinitcpio in chroot
        self.chroot_command(&["mkinitcpio", "-P"]).await?;
        Ok(())
    }
    
    async fn generate_pacman_conf(&self) -> Result<()> {
        let pacman_conf = r#"
[options]
HoldPkg     = pacman glibc
Architecture = auto
Color
CheckSpace
ParallelDownloads = 8
SigLevel    = Required DatabaseOptional
LocalFileSigLevel = Optional

[core]
Include = /etc/pacman.d/mirrorlist

[extra]
Include = /etc/pacman.d/mirrorlist

[community]
Include = /etc/pacman.d/mirrorlist

# [retro-os]
# SigLevel = Required DatabaseOptional
# Server = https://packages.retro-os.org/$repo/$arch
"#;
        fs::write(self.target_root.join("etc/pacman.conf"), pacman_conf).await?;
        
        // Generate mirrorlist
        let mirrorlist = r#"## RetroOS mirrorlist
Server = https://mirror.retro-os.org/$repo/os/$arch
Server = https://mirrors.retro-os.org/$repo/os/$arch
"#;
        fs::write(self.target_root.join("etc/pacman.d/mirrorlist"), mirrorlist).await?;
        
        Ok(())
    }
    
    async fn create_initramfs(&self) -> Result<()> {
        // Already done by mkinitcpio in generate_mkinitcpio
        Ok(())
    }
    
    async fn setup_users(&self) -> Result<()> {
        // Set root password
        if let Some(password) = &self.config.users.root_password {
            self.chroot_command(&["sh", "-c", &format!("echo 'root:{password}' | chpasswd")]).await?;
        }
        
        if self.config.users.root_locked {
            self.chroot_command(&["passwd", "-l", "root"]).await?;
        }
        
        // Create users
        for user in &self.config.users.users {
            let mut cmd = vec!["useradd", "-m", "-s", &user.shell];
            
            if let Some(uid) = user.uid {
                cmd.extend(["-u", &uid.to_string()]);
            }
            if let Some(gid) = user.gid {
                cmd.extend(["-g", &gid.to_string()]);
            }
            if !user.groups.is_empty() {
                cmd.extend(["-G", &user.groups.join(",")]);
            }
            cmd.push(&user.name);
            
            self.chroot_command(&cmd).await?;
            
            // Set password
            if let Some(password) = &user.password {
                self.chroot_command(&["sh", "-c", &format!("echo '{}:{}' | chpasswd", user.name, password)]).await?;
            } else if let Some(hash) = &user.password_hash {
                self.chroot_command(&["sh", "-c", &format!("echo '{}:{}' | chpasswd -e", user.name, hash)]).await?;
            }
            
            // Add SSH keys
            if !user.ssh_keys.is_empty() {
                let ssh_dir = self.target_root.join("home").join(&user.name).join(".ssh");
                fs::create_dir_all(&ssh_dir).await?;
                let authorized_keys = user.ssh_keys.join("\n");
                fs::write(ssh_dir.join("authorized_keys"), authorized_keys).await?;
                
                // Fix permissions
                self.chroot_command(&["chown", "-R", &format!("{}:{}", user.name, user.name), &format!("/home/{}/.ssh", user.name)]).await?;
                self.chroot_command(&["chmod", "700", &format!("/home/{}/.ssh", user.name)]).await?;
                self.chroot_command(&["chmod", "600", &format!("/home/{}/.ssh/authorized_keys", user.name)]).await?;
            }
        }
        
        // Configure sudo
        let sudoers = format!("%{} ALL=(ALL:ALL) ALL\n", self.config.users.sudo_group);
        fs::write(self.target_root.join("etc/sudoers.d/10-installer"), sudoers).await?;
        self.chroot_command(&["chmod", "440", "/etc/sudoers.d/10-installer"]).await?;
        
        // Auto-login
        if let Some(user) = &self.config.users.auto_login {
            let getty_dir = self.target_root.join("etc/systemd/system/getty@tty1.service.d");
            fs::create_dir_all(&getty_dir).await?;
            let override_conf = format!(
                r#"[Service]
ExecStart=
ExecStart=-/usr/bin/agetty --autologin {} --noclear %I $TERM
"#,
                user
            );
            fs::write(getty_dir.join("override.conf"), override_conf).await?;
        }
        
        Ok(())
    }
    
    async fn configure_network(&self) -> Result<()> {
        // Enable NetworkManager
        self.chroot_command(&["systemctl", "enable", "NetworkManager"]).await?;
        
        if self.config.network.dhcp {
            // Default NetworkManager handles DHCP
        } else if let Some(static_ip) = &self.config.network.static_ip {
            // Create NetworkManager connection
            let nm_conn = format!(
                r#"[connection]
id=static-{}
type=ethernet
interface-name={}

[ipv4]
address1={}/{}
gateway={}
method=manual
dns={};
dns-search={};

[ipv6]
method=disabled
"#,
                static_ip.interface,
                static_ip.interface,
                static_ip.address.split('/').next().unwrap_or(""),
                static_ip.address.split('/').nth(1).unwrap_or("24"),
                static_ip.gateway,
                self.config.network.dns_servers.join(";"),
                self.config.network.dns_search.join(";"),
            );
            
            let conn_dir = self.target_root.join("etc/NetworkManager/system-connections");
            fs::create_dir_all(&conn_dir).await?;
            fs::write(conn_dir.join(format!("{}.nmconnection", static_ip.interface)), nm_conn).await?;
            self.chroot_command(&["chmod", "600", &format!("/etc/NetworkManager/system-connections/{}.nmconnection", static_ip.interface)]).await?;
        }
        
        // Configure DNS
        let resolved_conf = format!(
            "[Resolve]\nDNS={}\nDomains={}\n",
            self.config.network.dns_servers.join(" "),
            self.config.network.dns_search.join(" ")
        );
        fs::write(self.target_root.join("etc/systemd/resolved.conf"), resolved_conf).await?;
        self.chroot_command(&["systemctl", "enable", "systemd-resolved"]).await?;
        
        // Configure NTP
        let timesyncd = format!(
            "[Time]\nNTP={}\n",
            self.config.network.ntp_servers.join(" ")
        );
        fs::write(self.target_root.join("etc/systemd/timesyncd.conf"), timesyncd).await?;
        self.chroot_command(&["systemctl", "enable", "systemd-timesyncd"]).await?;
        
        // Firewall
        if self.config.network.firewall {
            self.chroot_command(&["systemctl", "enable", "ufw"]).await?;
        }
        
        // SSH
        if self.config.network.ssh_enabled {
            self.chroot_command(&["systemctl", "enable", "sshd"]).await?;
        }
        
        Ok(())
    }
    
    async fn set_locale_timezone(&self) -> Result<()> {
        // Already done in configure_system
        Ok(())
    }
    
    async fn apply_security(&self) -> Result<()> {
        if self.config.security.apparmor {
            self.chroot_command(&["systemctl", "enable", "apparmor"]).await?;
        }
        
        if self.config.security.selinux {
            self.chroot_command(&["systemctl", "enable", "selinux"]).await?;
        }
        
        if self.config.security.audit {
            self.chroot_command(&["systemctl", "enable", "auditd"]).await?;
        }
        
        // Lockdown mode
        if self.config.security.lockdown != crate::config::LockdownMode::None {
            let lockdown = match self.config.security.lockdown {
                crate::config::LockdownMode::Integrity => "integrity",
                crate::config::LockdownMode::Confidentiality => "confidentiality",
                _ => "none",
            };
            let kernel_params = format!("lockdown={}", lockdown);
            self.add_kernel_param(&kernel_params).await?;
        }
        
        Ok(())
    }
    
    async fn add_kernel_param(&self, param: &str) -> Result<()> {
        // Add to bootloader config
        self.bootloader.add_kernel_param(param).await
    }
    
    async fn finalize(&self) -> Result<()> {
        // Sync filesystems
        sync();
        
        // Unmount virtual filesystems
        for mount_point in ["run", "dev/pts", "dev", "sys", "proc"] {
            let path = self.target_root.join(mount_point);
            if path.exists() {
                nix::mount::umount(path)?;
            }
        }
        
        // Unmount partitions
        for partition in self.partitioner.partitions.iter().rev() {
            if partition.mountpoint != "swap" {
                let mount_point = if partition.mountpoint == "/" {
                    &self.target_root
                } else if partition.mountpoint == "esp" {
                    &self.target_root.join("boot/efi")
                } else {
                    &self.target_root.join(partition.mountpoint.strip_prefix("/").unwrap_or(&partition.mountpoint))
                };
                
                if mount_point.exists() {
                    let _ = nix::mount::umount(mount_point);
                }
            }
        }
        
        // Swap off
        for partition in &self.partitioner.partitions {
            if partition.mountpoint == "swap" {
                let _ = Command::new("swapoff").arg(&partition.device).output();
            }
        }
        
        Ok(())
    }
    
    async fn chroot_command(&self, args: &[&str]) -> Result<()> {
        let mut cmd = Command::new("arch-chroot");
        cmd.arg(self.target_root.to_str().unwrap());
        cmd.args(args);
        
        let output = cmd.output()?;
        if !output.status.success() {
            return Err(anyhow!("Chroot command failed: {} - {}", args.join(" "), String::from_utf8_lossy(&output.stderr)));
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct PartitionInfo {
    pub device: String,
    pub partition_number: u32,
    pub size: u64,
    pub filesystem: FilesystemType,
    pub mountpoint: String,
    pub label: Option<String>,
    pub uuid: Option<String>,
    pub encrypted: bool,
    pub flags: Vec<PartitionFlag>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallResult {
    pub success: bool,
    pub target_disk: String,
    pub partitions: Vec<PartitionInfo>,
    pub installed_packages: Vec<String>,
    pub duration: std::time::Duration,
}