//! Dynamical map trait and logistic map implementation.

/// A 1D discrete-time dynamical system `x_{n+1} = f(x_n)`.
pub trait DynamicalMap: Send + Sync {
    /// Evaluates the map at `x`.
    fn eval(&self, x: f64) -> f64;
}

impl<F> DynamicalMap for F
where
    F: Fn(f64) -> f64 + Send + Sync,
{
    fn eval(&self, x: f64) -> f64 {
        self(x)
    }
}

/// Classic logistic map `x_{n+1} = r * x_n * (1 - x_n)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogisticMap {
    pub r: f64,
}

impl LogisticMap {
    /// Creates a new [`LogisticMap`] with growth parameter `r`.
    #[must_use]
    pub const fn new(r: f64) -> Self {
        Self { r }
    }

    /// Evaluates `r * x * (1.0 - x)`.
    #[must_use]
    pub fn eval(&self, x: f64) -> f64 {
        self.r * x * (1.0 - x)
    }
}

impl DynamicalMap for LogisticMap {
    fn eval(&self, x: f64) -> f64 {
        LogisticMap::eval(self, x)
    }
}

/// Factory function constructing a [`LogisticMap`] for parameter `r`.
#[must_use]
pub const fn make_logistic_map(r: f64) -> LogisticMap {
    LogisticMap::new(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logistic_map_fixed_point_and_boundaries() {
        let map = make_logistic_map(2.0);
        assert!((map.eval(0.5) - 0.5).abs() < 1e-12);
        assert!((map.eval(0.0) - 0.0).abs() < 1e-12);
        assert!((map.eval(1.0) - 0.0).abs() < 1e-12);
    }

    #[test]
    fn logistic_map_r4_peak() {
        let map = LogisticMap::new(4.0);
        assert!((map.eval(0.5) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn trait_dispatch_works_for_struct_and_closure() {
        let m1: &dyn DynamicalMap = &LogisticMap::new(3.5);
        let closure = |x: f64| 3.5 * x * (1.0 - x);
        let m2: &dyn DynamicalMap = &closure;
        assert!((m1.eval(0.3) - m2.eval(0.3)).abs() < 1e-12);
    }
}
