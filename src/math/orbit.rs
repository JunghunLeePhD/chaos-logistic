//! Function composition, iteration, and orbit generation.

use super::map::DynamicalMap;

/// Identity function `f(x) = x`.
#[must_use]
pub const fn identity(x: f64) -> f64 {
    x
}

/// Composes two functions: `(f o g)(x) = f(g(x))`.
pub fn compose<F, G>(f: F, g: G) -> impl Fn(f64) -> f64
where
    F: Fn(f64) -> f64,
    G: Fn(f64) -> f64,
{
    move |x| f(g(x))
}

/// Returns a closure applying `f` `n` times (`n == 0` yields the identity).
pub fn power<F>(f: F, n: usize) -> impl Fn(f64) -> f64
where
    F: Fn(f64) -> f64,
{
    move |x| {
        let mut result = x;
        for _ in 0..n {
            result = f(result);
        }
        result
    }
}

/// Generates an orbit of length `iterations + 1` after skipping `skip_transient` steps.
#[must_use]
pub fn orbit<M: DynamicalMap + ?Sized>(
    map: &M,
    x0: f64,
    iterations: usize,
    skip_transient: usize,
) -> Vec<f64> {
    let mut current_x = power(|x| map.eval(x), skip_transient)(x0);
    let mut values = Vec::with_capacity(iterations + 1);
    values.push(current_x);

    for _ in 0..iterations {
        current_x = map.eval(current_x);
        values.push(current_x);
    }

    values
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::map::make_logistic_map;

    #[test]
    fn identity_and_compose_work() {
        assert!((identity(0.42) - 0.42).abs() < 1e-12);
        let h = compose(|x| x + 1.0, |x| x * 2.0);
        assert!((h(3.0) - 7.0).abs() < 1e-12);
    }

    #[test]
    fn power_handles_zero_and_positive_exponents() {
        let p0 = power(|x| x * 2.0, 0);
        let p1 = power(|x| x * 2.0, 1);
        let p3 = power(|x| x * 2.0, 3);
        assert!((p0(5.0) - 5.0).abs() < 1e-12);
        assert!((p1(5.0) - 10.0).abs() < 1e-12);
        assert!((p3(5.0) - 40.0).abs() < 1e-12);
    }

    #[test]
    fn orbit_fixed_point_and_period_two() {
        let fixed_map = make_logistic_map(2.5);
        let fixed_orbit = orbit(&fixed_map, 0.2, 5, 200);
        assert_eq!(fixed_orbit.len(), 6);
        for &v in &fixed_orbit {
            assert!((v - 0.6).abs() < 1e-9);
        }

        let p2_map = make_logistic_map(3.2);
        let p2_orbit = orbit(&p2_map, 0.5, 4, 200);
        assert_eq!(p2_orbit.len(), 5);
        assert!((p2_orbit[0] - p2_orbit[2]).abs() < 1e-9);
        assert!((p2_orbit[1] - p2_orbit[3]).abs() < 1e-9);
        assert!((p2_orbit[0] - p2_orbit[1]).abs() > 0.1);
    }
}
