const ANIMATION_SPEED: f32 = 0.85;

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn segment(value: f32, start: f32, end: f32) -> f32 {
    smoothstep(((value - start) / (end - start)).clamp(0.0, 1.0))
}

pub struct Spring {
    pub value: f32,
    pub velocity: f32,
    pub target: f32,
}

impl Spring {
    pub fn new(value: f32) -> Self {
        Self {
            value,
            velocity: 0.0,
            target: value,
        }
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    pub fn update(&mut self, dt: f32, frequency: f32) {
        let dt = dt.clamp(0.0, 0.05);

        let speed = if frequency >= 28.0 {
            0.95
        } else {
            ANIMATION_SPEED
        };

        let frequency = frequency * speed;

        let displacement = self.value - self.target;

        let combined = self.velocity + frequency * displacement;

        let decay = (-frequency * dt).exp();

        self.value = self.target + (displacement + combined * dt) * decay;

        self.velocity = (self.velocity - frequency * combined * dt) * decay;

        if (self.value - self.target).abs() < 0.0005 && self.velocity.abs() < 0.005 {
            self.value = self.target;
            self.velocity = 0.0;
        }
    }

    pub fn progress(&self) -> f32 {
        self.value.clamp(0.0, 1.0)
    }

    pub fn active(&self) -> bool {
        (self.value - self.target).abs() > 0.0005 || self.velocity.abs() > 0.005
    }
}
