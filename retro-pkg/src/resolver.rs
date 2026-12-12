//! Dependency resolver using SAT solving

use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Arc,
};

use anyhow::{anyhow, Result};
use minisat::{Solver, Lit, Var};
use petgraph::{graph::NodeIndex, Directed, Graph};
use serde::{Deserialize, Serialize};

use crate::types::{Architecture, Dependency, Package, PackageId, Version, VersionReq};
use crate::database::PackageDatabase;

/// Dependency resolver with SAT-based solving
pub struct DependencyResolver {
    db: Arc<PackageDatabase>,
    installed: HashSet<PackageId>,
    available: HashMap<String, Vec<Package>>, // name -> packages
}

impl DependencyResolver {
    pub fn new(db: Arc<PackageDatabase>) -> Result<Self> {
        let installed = db.list_installed()?
            .into_iter()
            .map(|p| p.id)
            .collect();
        
        let all = db.list_all()?;
        let mut available = HashMap::new();
        for pkg in all {
            available.entry(pkg.id.name.clone()).or_default().push(pkg);
        }
        
        Ok(Self { db, installed, available })
    }
    
    /// Resolve dependencies for installation
    pub fn resolve_install(&self, targets: &[PackageId]) -> Result<Resolution> {
        let mut resolver = ResolutionContext::new(self)?;
        
        for target in targets {
            resolver.require_package(target)?;
        }
        
        resolver.solve()
    }
    
    /// Resolve dependencies for removal
    pub fn resolve_remove(&self, targets: &[PackageId], cascade: bool) -> Result<RemovalPlan> {
        let mut to_remove = Vec::new();
        let mut visited = HashSet::new();
        
        for target in targets {
            self.collect_dependents(target, cascade, &mut to_remove, &mut visited)?;
        }
        
        // Check for protected packages
        for pkg_id in &to_remove {
            if self.is_protected(pkg_id) {
                return Err(anyhow!("Cannot remove protected package: {}", pkg_id));
            }
        }
        
        Ok(RemovalPlan { packages: to_remove })
    }
    
    /// Resolve upgrade for all packages
    pub fn resolve_upgrade(&self) -> Result<UpgradePlan> {
        let installed = self.db.list_installed()?;
        let mut upgrades = Vec::new();
        
        for pkg in installed {
            if let Some(available) = self.available.get(&pkg.id.name) {
                for candidate in available {
                    if candidate.id.version > pkg.id.version 
                        && candidate.id.architecture == pkg.id.architecture
                        && self.can_upgrade(&pkg, candidate)? {
                        upgrades.push(UpgradeItem {
                            from: pkg.id.clone(),
                            to: candidate.id.clone(),
                            repo: candidate.id.name.clone(), // Need actual repo name
                        });
                    }
                }
            }
        }
        
        // Resolve dependencies for upgrades
        let mut resolver = ResolutionContext::new(self)?;
        for upgrade in &upgrades {
            resolver.require_package(&upgrade.to)?;
        }
        
        let resolution = resolver.solve()?;
        
        Ok(UpgradePlan {
            upgrades: resolution.to_install.into_iter()
                .filter(|id| upgrades.iter().any(|u| u.to == *id))
                .collect(),
            dependencies: resolution.to_install.into_iter()
                .filter(|id| !upgrades.iter().any(|u| u.to == *id))
                .collect(),
        })
    }
    
    fn can_upgrade(&self, from: &Package, to: &Package) -> Result<bool> {
        // Check if dependencies are compatible
        // For now, assume yes if version increases
        Ok(true)
    }
    
    fn collect_dependents(
        &self,
        pkg: &PackageId,
        cascade: bool,
        to_remove: &mut Vec<PackageId>,
        visited: &mut HashSet<PackageId>,
    ) -> Result<()> {
        if visited.contains(pkg) {
            return Ok(());
        }
        visited.insert(pkg.clone());
        
        // Find packages that depend on this one
        let conn = self.db.db.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT package_id FROM dependencies WHERE dep_name = ? AND dep_type = 'depends' AND dep_optional = 0"
        )?;
        
        let dependents: Vec<String> = stmt.query_map(params![pkg.name], |row| row.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        
        for dep_id in dependents {
            if let Ok(dep_pkg) = dep_id.parse::<PackageId>() {
                if self.installed.contains(&dep_pkg) {
                    if cascade {
                        self.collect_dependents(&dep_pkg, true, to_remove, visited)?;
                        to_remove.push(dep_pkg);
                    } else {
                        return Err(anyhow!("Package {} is required by {}", pkg, dep_pkg));
                    }
                }
            }
        }
        
        if !to_remove.contains(pkg) {
            to_remove.push(pkg.clone());
        }
        
        Ok(())
    }
    
    fn is_protected(&self, pkg: &PackageId) -> bool {
        // Protect base system packages
        matches!(pkg.name.as_str(), 
            "base" | "linux" | "glibc" | "gcc-libs" | "systemd" | "bash" | "coreutils"
        )
    }
}

/// Resolution context for SAT solving
struct ResolutionContext<'a> {
    resolver: &'a DependencyResolver,
    solver: Solver,
    var_map: HashMap<PackageId, Var>,
    reverse_map: HashMap<Var, PackageId>,
    required: HashSet<PackageId>,
}

impl<'a> ResolutionContext<'a> {
    fn new(resolver: &'a DependencyResolver) -> Result<Self> {
        Ok(Self {
            resolver,
            solver: Solver::new(),
            var_map: HashMap::new(),
            reverse_map: HashMap::new(),
            required: HashSet::new(),
        })
    }
    
    fn require_package(&mut self, pkg: &PackageId) -> Result<()> {
        self.required.insert(pkg.clone());
        
        // Create variable for this package
        let var = self.get_var(pkg);
        self.solver.add_clause(&[Lit::new(var, false)]); // Must be true
        
        // Add dependency constraints
        self.add_package_constraints(pkg)?;
        
        Ok(())
    }
    
    fn get_var(&mut self, pkg: &PackageId) -> Var {
        if let Some(&var) = self.var_map.get(pkg) {
            return var;
        }
        
        let var = self.solver.new_var();
        self.var_map.insert(pkg.clone(), var);
        self.reverse_map.insert(var, pkg.clone());
        var
    }
    
    fn add_package_constraints(&mut self, pkg: &PackageId) -> Result<()> {
        // Get package details
        let pkg_details = self.resolver.db.get_package(pkg)?;
        if let Some(pkg_details) = pkg_details {
            let pkg_var = self.get_var(pkg);
            
            // For each dependency, add implication: pkg -> (dep1 OR dep2 OR ...)
            for dep in &pkg_details.dependencies {
                if dep.optional {
                    continue;
                }
                
                let candidates = self.find_candidates(&dep)?;
                if candidates.is_empty() {
                    return Err(anyhow!("No candidate for dependency {}", dep.name));
                }
                
                if candidates.len() == 1 {
                    let dep_var = self.get_var(&candidates[0]);
                    // pkg -> dep
                    self.solver.add_clause(&[Lit::new(pkg_var, true), Lit::new(dep_var, false)]);
                } else {
                    // pkg -> (dep1 OR dep2 OR ...)
                    let mut clause = vec![Lit::new(pkg_var, true)];
                    for cand in candidates {
                        clause.push(Lit::new(self.get_var(&cand), false));
                    }
                    self.solver.add_clause(&clause);
                }
            }
            
            // Conflicts: pkg -> NOT conflict
            for conflict in &pkg_details.conflicts {
                if let Some(conflict_pkgs) = self.resolver.available.get(conflict) {
                    for conflict_pkg in conflict_pkgs {
                        if self.resolver.installed.contains(&conflict_pkg.id) {
                            let conflict_var = self.get_var(&conflict_pkg.id);
                            // pkg -> NOT conflict
                            self.solver.add_clause(&[Lit::new(pkg_var, true), Lit::new(conflict_var, true)]);
                        }
                    }
                }
            }
        }
        
        Ok(())
    }
    
    fn find_candidates(&self, dep: &Dependency) -> Result<Vec<PackageId>> {
        let mut candidates = Vec::new();
        
        if let Some(packages) = self.resolver.available.get(&dep.name) {
            for pkg in packages {
                if !dep.version_req.matches(&pkg.id.version) {
                    continue;
                }
                if let Some(arch) = dep.architecture {
                    if pkg.id.architecture != arch && pkg.id.architecture != Architecture::Any {
                        continue;
                    }
                }
                // Prefer installed packages
                if self.resolver.installed.contains(&pkg.id) {
                    candidates.insert(0, pkg.id.clone());
                } else {
                    candidates.push(pkg.id.clone());
                }
            }
        }
        
        Ok(candidates)
    }
    
    fn solve(&mut self) -> Result<Resolution> {
        if !self.solver.solve() {
            return Err(anyhow!("Unable to resolve dependencies - conflicts detected"));
        }
        
        let model = self.solver.model().ok_or_else(|| anyhow!("No model found"))?;
        
        let mut to_install = Vec::new();
        let mut to_remove = Vec::new();
        
        for (var, pkg_id) in &self.reverse_map {
            let value = model.value(*var);
            let is_true = value.is_true();
            
            if is_true && !self.resolver.installed.contains(pkg_id) {
                to_install.push(pkg_id.clone());
            } else if !is_true && self.resolver.installed.contains(pkg_id) && !self.required.contains(pkg_id) {
                // Only remove if not explicitly required and not a dependency of required
                to_remove.push(pkg_id.clone());
            }
        }
        
        // Sort by dependency order
        to_install.sort_by_key(|id| self.dependency_depth(id));
        
        Ok(Resolution { to_install, to_remove })
    }
    
    fn dependency_depth(&self, pkg: &PackageId) -> usize {
        let mut depth = 0;
        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();
        queue.push_back(pkg.clone());
        
        while let Some(current) = queue.pop_front() {
            if visited.contains(&current) {
                continue;
            }
            visited.insert(current.clone());
            depth += 1;
            
            if let Some(pkg_details) = self.resolver.db.get_package(&current).ok().flatten() {
                for dep in &pkg_details.dependencies {
                    if let Some(candidates) = self.resolver.available.get(&dep.name) {
                        for cand in candidates {
                            if dep.version_req.matches(&cand.id.version) {
                                queue.push_back(cand.id.clone());
                            }
                        }
                    }
                }
            }
        }
        
        depth
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Resolution {
    pub to_install: Vec<PackageId>,
    pub to_remove: Vec<PackageId>,
    pub to_upgrade: Vec<UpgradeItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpgradeItem {
    pub from: PackageId,
    pub to: PackageId,
    pub repo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpgradePlan {
    pub upgrades: Vec<PackageId>,
    pub dependencies: Vec<PackageId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemovalPlan {
    pub packages: Vec<PackageId>,
}

/// Dependency graph for visualization
pub struct DependencyGraph {
    graph: Graph<PackageId, DependencyEdge, Directed>,
    node_map: HashMap<PackageId, NodeIndex>,
}

#[derive(Debug, Clone)]
pub struct DependencyEdge {
    pub dep_type: String,
    pub version_req: String,
}

impl DependencyGraph {
    pub fn new() -> Self {
        Self {
            graph: Graph::new(),
            node_map: HashMap::new(),
        }
    }
    
    pub fn add_package(&mut self, pkg: &PackageId) -> NodeIndex {
        if let Some(&idx) = self.node_map.get(pkg) {
            return idx;
        }
        let idx = self.graph.add_node(pkg.clone());
        self.node_map.insert(pkg.clone(), idx);
        idx
    }
    
    pub fn add_dependency(&mut self, from: &PackageId, to: &PackageId, dep_type: String, version_req: String) {
        let from_idx = self.add_package(from);
        let to_idx = self.add_package(to);
        self.graph.add_edge(from_idx, to_idx, DependencyEdge { dep_type, version_req });
    }
    
    pub fn find_cycles(&self) -> Vec<Vec<PackageId>> {
        // Use petgraph's cycle detection
        Vec::new()
    }
    
    pub fn dot(&self) -> String {
        let mut dot = String::from("digraph dependencies {\n");
        for edge in self.graph.edge_indices() {
            let (source, target) = self.graph.edge_endpoints(edge).unwrap();
            let from = &self.graph[source];
            let to = &self.graph[target];
            let edge_data = &self.graph[edge];
            dot.push_str(&format!("  \"{}\" -> \"{}\" [label=\"{} {}\"];\n", 
                from, to, edge_data.dep_type, edge_data.version_req));
        }
        dot.push_str("}\n");
        dot
    }
}