//! Animation system for smooth transitions

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use smithay::utils::{Logical, Point, Rectangle, Size};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Easing {
    Linear,
    EaseInQuad,
    EaseOutQuad,
    EaseInOutQuad,
    EaseInCubic,
    EaseOutCubic,
    EaseInOutCubic,
    EaseInQuart,
    EaseOutQuart,
    EaseInOutQuart,
    EaseInQuint,
    EaseOutQuint,
    EaseInOutQuint,
    EaseInSine,
    EaseOutSine,
    EaseInOutSine,
    EaseInExpo,
    EaseOutExpo,
    EaseInOutExpo,
    EaseInCirc,
    EaseOutCirc,
    EaseInOutCirc,
    EaseInBack,
    EaseOutBack,
    EaseInOutBack,
    EaseInElastic,
    EaseOutElastic,
    EaseInOutElastic,
    EaseInBounce,
    EaseOutBounce,
    EaseInOutBounce,
}

impl Easing {
    pub fn apply(&self, t: f64) -> f64 {
        match self {
            Easing::Linear => t,
            Easing::EaseInQuad => t * t,
            Easing::EaseOutQuad => 1.0 - (1.0 - t) * (1.0 - t),
            Easing::EaseInOutQuad => {
                if t < 0.5 { 2.0 * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(2) / 2.0 }
            }
            Easing::EaseInCubic => t * t * t,
            Easing::EaseOutCubic => 1.0 - (1.0 - t).powi(3),
            Easing::EaseInOutCubic => {
                if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
            }
            Easing::EaseInQuart => t * t * t * t,
            Easing::EaseOutQuart => 1.0 - (1.0 - t).powi(4),
            Easing::EaseInOutQuart => {
                if t < 0.5 { 8.0 * t * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(4) / 2.0 }
            }
            Easing::EaseInQuint => t * t * t * t * t,
            Easing::EaseOutQuint => 1.0 - (1.0 - t).powi(5),
            Easing::EaseInOutQuint => {
                if t < 0.5 { 16.0 * t * t * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(5) / 2.0 }
            }
            Easing::EaseInSine => 1.0 - (t * std::f64::consts::PI / 2.0).cos(),
            Easing::EaseOutSine => (t * std::f64::consts::PI / 2.0).sin(),
            Easing::EaseInOutSine => -(std::f64::consts::PI * t).cos() / 2.0 + 0.5,
            Easing::EaseInExpo => if t == 0.0 { 0.0 } else { 2.0_f64.powf(10.0 * (t - 1.0)) },
            Easing::EaseOutExpo => if t == 1.0 { 1.0 } else { 1.0 - 2.0_f64.powf(-10.0 * t) },
            Easing::EaseInOutExpo => {
                if t == 0.0 { 0.0 }
                else if t == 1.0 { 1.0 }
                else if t < 0.5 { 2.0_f64.powf(20.0 * t - 10.0) / 2.0 }
                else { (2.0 - 2.0_f64.powf(-20.0 * t + 10.0)) / 2.0 }
            }
            Easing::EaseInCirc => 1.0 - (1.0 - t * t).sqrt(),
            Easing::EaseOutCirc => (1.0 - (t - 1.0) * (t - 1.0)).sqrt(),
            Easing::EaseInOutCirc => {
                if t < 0.5 { (1.0 - (1.0 - (2.0 * t).powi(2)).sqrt()) / 2.0 }
                else { ((1.0 - (-2.0 * t + 2.0).powi(2)).sqrt() + 1.0) / 2.0 }
            }
            Easing::EaseInBack => 2.70158 * t * t * t - 1.70158 * t * t,
            Easing::EaseOutBack => 1.0 + 2.70158 * (t - 1.0).powi(3) + 1.70158 * (t - 1.0).powi(2),
            Easing::EaseInOutBack => {
                if t < 0.5 {
                    (2.0 * t).powi(2) * (3.70158 * 2.0 * t - 2.70158) / 2.0
                } else {
                    (2.0 * t - 2.0).powi(2) * (3.70158 * (2.0 * t - 2.0) + 2.70158) / 2.0 + 1.0
                }
            }
            Easing::EaseInElastic => {
                if t == 0.0 { 0.0 }
                else if t == 1.0 { 1.0 }
                else { -2.0_f64.powf(10.0 * t - 10.0) * (10.0 * t - 10.75).sin() * (2.0 * std::f64::consts::PI / 3.0) }
            }
            Easing::EaseOutElastic => {
                if t == 0.0 { 0.0 }
                else if t == 1.0 { 1.0 }
                else { 2.0_f64.powf(-10.0 * t) * (10.0 * t - 0.75).sin() * (2.0 * std::f64::consts::PI / 3.0) + 1.0 }
            }
            Easing::EaseInOutElastic => {
                if t == 0.0 { 0.0 }
                else if t == 1.0 { 1.0 }
                else if t < 0.5 {
                    -(2.0_f64.powf(20.0 * t - 10.0) * (20.0 * t - 11.125).sin() * (2.0 * std::f64::consts::PI / 4.5)) / 2.0
                } else {
                    (2.0_f64.powf(-20.0 * t + 10.0) * (20.0 * t - 11.125).sin() * (2.0 * std::f64::consts::PI / 4.5)) / 2.0 + 1.0
                }
            }
            Easing::EaseInBounce => 1.0 - Self::bounce_out(1.0 - t),
            Easing::EaseOutBounce => Self::bounce_out(t),
            Easing::EaseInOutBounce => {
                if t < 0.5 { (1.0 - Self::bounce_out(1.0 - 2.0 * t)) / 2.0 }
                else { (1.0 + Self::bounce_out(2.0 * t - 1.0)) / 2.0 }
            }
        }
    }
    
    fn bounce_out(t: f64) -> f64 {
        const N1: f64 = 7.5625;
        const D1: f64 = 2.75;
        if t < 1.0 / D1 {
            N1 * t * t
        } else if t < 2.0 / D1 {
            N1 * (t - 1.5 / D1) * (t - 1.5 / D1) + 0.75
        } else if t < 2.5 / D1 {
            N1 * (t - 2.25 / D1) * (t - 2.25 / D1) + 0.9375
        } else {
            N1 * (t - 2.625 / D1) * (t - 2.625 / D1) + 0.984375
        }
    }
}

#[derive(Debug, Clone)]
pub struct Animation<T> {
    pub id: u64,
    pub start_value: T,
    pub target_value: T,
    pub current_value: T,
    pub duration: Duration,
    pub elapsed: Duration,
    pub easing: Easing,
    pub started_at: Instant,
    pub finished: bool,
    pub on_complete: Option<Box<dyn FnOnce() + Send>>,
}

impl<T: Clone + Copy + std::ops::Add<Output = T> + std::ops::Sub<Output = T> + std::ops::Mul<f64, Output = T>> Animation<T> {
    pub fn new(
        start: T,
        target: T,
        duration: Duration,
        easing: Easing,
    ) -> Self {
        Self {
            id: generate_animation_id(),
            start_value: start,
            target_value: target,
            current_value: start,
            duration,
            elapsed: Duration::ZERO,
            easing,
            started_at: Instant::now(),
            finished: false,
            on_complete: None,
        }
    }
    
    pub fn with_completion<F: FnOnce() + Send + 'static>(mut self, f: F) -> Self {
        self.on_complete = Some(Box::new(f));
        self
    }
    
    pub fn update(&mut self, dt: Duration) -> bool {
        self.elapsed += dt;
        
        if self.elapsed >= self.duration {
            self.current_value = self.target_value;
            self.finished = true;
            
            if let Some(cb) = self.on_complete.take() {
                cb();
            }
            false
        } else {
            let t = self.elapsed.as_secs_f64() / self.duration.as_secs_f64();
            let eased = self.easing.apply(t);
            self.current_value = self.start_value + (self.target_value - self.start_value) * eased;
            true
        }
    }
    
    pub fn current(&self) -> T {
        self.current_value
    }
    
    pub fn progress(&self) -> f64 {
        (self.elapsed.as_secs_f64() / self.duration.as_secs_f64()).min(1.0)
    }
    
    pub fn is_finished(&self) -> bool {
        self.finished
    }
    
    pub fn reverse(&mut self) {
        std::mem::swap(&mut self.start_value, &mut self.target_value);
        self.elapsed = Duration::ZERO;
        self.finished = false;
        self.started_at = Instant::now();
    }
}

// Specialized animations for common types
pub type PointAnimation = Animation<Point<f64, Logical>>;
pub type SizeAnimation = Animation<Size<i32, Logical>>;
pub type RectAnimation = Animation<Rectangle<i32, Logical>>;
pub type FloatAnimation = Animation<f64>;
pub type IntAnimation = Animation<i32>;
pub type ColorAnimation = Animation<[f32; 4]>; // RGBA

pub struct AnimationManager {
    animations: HashMap<u64, Box<dyn AnimationTrait>>,
    next_id: u64,
}

trait AnimationTrait: Send {
    fn update(&mut self, dt: Duration) -> bool;
    fn is_finished(&self) -> bool;
    fn id(&self) -> u64;
}

impl<T: Clone + Copy + std::ops::Add<Output = T> + std::ops::Sub<Output = T> + std::ops::Mul<f64, Output = T> + Send + 'static>
    AnimationTrait for Animation<T>
{
    fn update(&mut self, dt: Duration) -> bool {
        self.update(dt)
    }
    
    fn is_finished(&self) -> bool {
        self.finished
    }
    
    fn id(&self) -> u64 {
        self.id
    }
}

impl AnimationManager {
    pub fn new() -> Self {
        Self {
            animations: HashMap::new(),
            next_id: 1,
        }
    }
    
    pub fn add<T: Clone + Copy + std::ops::Add<Output = T> + std::ops::Sub<Output = T> + std::ops::Mul<f64, Output = T> + Send + 'static>(
        &mut self,
        anim: Animation<T>,
    ) -> u64 {
        let id = anim.id;
        self.animations.insert(id, Box::new(anim));
        id
    }
    
    pub fn add_point(
        &mut self,
        start: Point<f64, Logical>,
        target: Point<f64, Logical>,
        duration: Duration,
        easing: Easing,
    ) -> u64 {
        self.add(Animation::new(start, target, duration, easing))
    }
    
    pub fn add_rect(
        &mut self,
        start: Rectangle<i32, Logical>,
        target: Rectangle<i32, Logical>,
        duration: Duration,
        easing: Easing,
    ) -> u64 {
        self.add(Animation::new(start, target, duration, easing))
    }
    
    pub fn add_float(
        &mut self,
        start: f64,
        target: f64,
        duration: Duration,
        easing: Easing,
    ) -> u64 {
        self.add(Animation::new(start, target, duration, easing))
    }
    
    pub fn update(&mut self, dt: Duration) {
        let finished_ids: Vec<u64> = self.animations
            .values_mut()
            .filter_map(|anim| {
                if !anim.update(dt) {
                    Some(anim.id())
                } else {
                    None
                }
            })
            .collect();
        
        for id in finished_ids {
            self.animations.remove(&id);
        }
    }
    
    pub fn get_point(&self, id: u64) -> Option<Point<f64, Logical>> {
        self.animations.get(&id)
            .and_then(|a| a.as_any().downcast_ref::<PointAnimation>())
            .map(|a| a.current())
    }
    
    pub fn get_rect(&self, id: u64) -> Option<Rectangle<i32, Logical>> {
        self.animations.get(&id)
            .and_then(|a| a.as_any().downcast_ref::<RectAnimation>())
            .map(|a| a.current())
    }
    
    pub fn get_float(&self, id: u64) -> Option<f64> {
        self.animations.get(&id)
            .and_then(|a| a.as_any().downcast_ref::<FloatAnimation>())
            .map(|a| a.current())
    }
    
    pub fn cancel(&mut self, id: u64) {
        self.animations.remove(&id);
    }
    
    pub fn cancel_all(&mut self) {
        self.animations.clear();
    }
    
    pub fn active_count(&self) -> usize {
        self.animations.len()
    }
}

use std::any::Any;

trait AnimationTrait: Send {
    fn update(&mut self, dt: Duration) -> bool;
    fn is_finished(&self) -> bool;
    fn id(&self) -> u64;
    fn as_any(&self) -> &dyn Any;
}

impl<T: Clone + Copy + std::ops::Add<Output = T> + std::ops::Sub<Output = T> + std::ops::Mul<f64, Output = T> + Send + 'static>
    AnimationTrait for Animation<T>
{
    fn update(&mut self, dt: Duration) -> bool {
        self.update(dt)
    }
    
    fn is_finished(&self) -> bool {
        self.finished
    }
    
    fn id(&self) -> u64 {
        self.id
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

use std::sync::atomic::{AtomicU64, Ordering};
static ANIMATION_ID_COUNTER: AtomicU64 = AtomicU64::new(1);

fn generate_animation_id() -> u64 {
    ANIMATION_ID_COUNTER.fetch_add(1, Ordering::Relaxed)
}

// Spring animation for physics-based motion
pub struct SpringAnimation<T> {
    pub current: T,
    pub target: T,
    pub velocity: T,
    pub stiffness: f64,
    pub damping: f64,
    pub mass: f64,
    pub precision: f64,
    pub finished: bool,
}

impl<T: Clone + Copy + std::ops::Add<Output = T> + std::ops::Sub<Output = T> + std::ops::Mul<f64, Output = T>> SpringAnimation<T> {
    pub fn new(target: T, stiffness: f64, damping: f64) -> Self {
        Self {
            current: target,
            target,
            velocity: T::zero(),
            stiffness,
            damping,
            mass: 1.0,
            precision: 0.01,
            finished: true,
        }
    }
    
    pub fn set_target(&mut self, target: T) {
        self.target = target;
        self.finished = false;
    }
    
    pub fn update(&mut self, dt: Duration) -> bool {
        let dt = dt.as_secs_f64();
        
        // Spring force: F = -k * x
        // Damping force: F = -c * v
        // Acceleration: a = F / m
        let displacement = self.current - self.target;
        let spring_force = displacement * -self.stiffness;
        let damping_force = self.velocity * -self.damping;
        let acceleration = (spring_force + damping_force) * (1.0 / self.mass);
        
        self.velocity = self.velocity + acceleration * dt;
        self.current = self.current + self.velocity * dt;
        
        // Check if settled
        let settled = displacement.magnitude() < self.precision && self.velocity.magnitude() < self.precision;
        if settled {
            self.current = self.target;
            self.velocity = T::zero();
            self.finished = true;
            false
        } else {
            true
        }
    }
}

// Extension trait for magnitude
trait Magnitude {
    fn magnitude(&self) -> f64;
    fn zero() -> Self;
}

impl Magnitude for f64 {
    fn magnitude(&self) -> f64 { self.abs() }
    fn zero() -> Self { 0.0 }
}

impl Magnitude for Point<f64, Logical> {
    fn magnitude(&self) -> f64 { (self.x * self.x + self.y * self.y).sqrt() }
    fn zero() -> Self { Point::from((0.0, 0.0)) }
}

impl<T: Magnitude> Magnitude for Rectangle<T, Logical> {
    fn magnitude(&self) -> f64 { self.size.w.magnitude() + self.size.h.magnitude() }
    fn zero() -> Self { Rectangle::from_loc_and_size(T::zero(), T::zero()) }
}