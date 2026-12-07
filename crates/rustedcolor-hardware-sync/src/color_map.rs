use rustedcolor_core::RgbColor;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ColorStop {
    pub value: f64,
    pub color: RgbColor,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MeasureColor {
    pub stops: Vec<ColorStop>,
}

impl Default for MeasureColor {
    fn default() -> Self {
        Self {
            stops: vec![
                ColorStop { value: 30.0, color: RgbColor::from_rgb(0, 180, 255) },
                ColorStop { value: 60.0, color: RgbColor::from_rgb(0, 255, 80) },
                ColorStop { value: 85.0, color: RgbColor::from_rgb(255, 40, 0) },
            ],
        }
    }
}

impl MeasureColor {
    pub fn min_value(&self) -> f64 {
        self.stops
            .iter()
            .map(|s| s.value)
            .fold(f64::INFINITY, f64::min)
    }

    pub fn max_value(&self) -> f64 {
        self.stops
            .iter()
            .map(|s| s.value)
            .fold(f64::NEG_INFINITY, f64::max)
    }

    pub fn normalized(&self, value: f64) -> f32 {
        let min = self.min_value();
        let max = self.max_value();
        if !min.is_finite() || !max.is_finite() || (max - min).abs() < 1e-6 {
            return 0.0;
        }
        ((value - min) / (max - min)).clamp(0.0, 1.0) as f32
    }

    /// Sample the multi-stop linear color gradient at `value`.
    pub fn sample(&self, value: f64) -> RgbColor {
        if self.stops.is_empty() {
            return RgbColor::BLACK;
        }
        if self.stops.len() == 1 {
            return self.stops[0].color;
        }
        let mut sorted = self.stops.clone();
        sorted.sort_by(|a, b| a.value.total_cmp(&b.value));

        if value <= sorted[0].value {
            return sorted[0].color;
        }
        if value >= sorted[sorted.len() - 1].value {
            return sorted[sorted.len() - 1].color;
        }
        for w in sorted.windows(2) {
            if value >= w[0].value && value <= w[1].value {
                let span = (w[1].value - w[0].value).max(1e-6);
                let t = ((value - w[0].value) / span) as f32;
                return w[0].color.lerp(w[1].color, t);
            }
        }
        sorted.last().unwrap().color
    }

    /// Render LEDs for a zone in either solid color or percentage-fill mode.
    pub fn render_zone(
        &self,
        value: f64,
        led_count: usize,
        is_percentage_fill: bool,
        reverse: bool,
        brightness_pct: u32,
    ) -> Vec<RgbColor> {
        let br = (brightness_pct.min(100) as f32) / 100.0;
        if led_count == 0 {
            return Vec::new();
        }
        if !is_percentage_fill {
            let col = self.sample(value).scale(br);
            return vec![col; led_count];
        }

        let frac = self.normalized(value);
        let fill_leds = frac * led_count as f32;
        let min = self.min_value();
        let max = self.max_value();
        let mut out = vec![RgbColor::BLACK; led_count];
        for i in 0..led_count {
            let led_pos = i as f32;
            let cov = (fill_leds - led_pos).clamp(0.0, 1.0);
            if cov > 0.0 {
                let led_t = (i as f64 + 0.5) / led_count as f64;
                let led_val = min + (max - min) * led_t;
                let col = self.sample(led_val).scale(br * cov);
                let dst = if reverse { led_count - 1 - i } else { i };
                out[dst] = col;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gradient_and_percent_fill() {
        let mc = MeasureColor {
            stops: vec![
                ColorStop { value: 0.0, color: RgbColor::BLUE },
                ColorStop { value: 100.0, color: RgbColor::RED },
            ],
        };
        assert_eq!(mc.sample(0.0), RgbColor::BLUE);
        assert_eq!(mc.sample(100.0), RgbColor::RED);
        assert_eq!(mc.sample(50.0), RgbColor::from_rgb(128, 0, 128));

        let leds = mc.render_zone(50.0, 10, true, false, 100);
        assert_eq!(leds.len(), 10);
        assert_ne!(leds[0], RgbColor::BLACK);
        assert_eq!(leds[9], RgbColor::BLACK);
    }
}
