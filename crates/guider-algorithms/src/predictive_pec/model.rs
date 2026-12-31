use super::grid::Point;
use nalgebra::DMatrix;
use std::f64::consts::PI;

/// Kernel scales in seconds and amplitudes in pixels, ordered as
/// long-term drift, periodic gear error and short-lived noise.
#[derive(Clone, Copy)]
pub struct Model {
    pub scales: [f64; 3],
    pub amplitudes: [f64; 3],
    pub period: f64,
}
impl Default for Model {
    fn default() -> Self {
        Self {
            scales: [700., 10., 25.],
            amplitudes: [20., 20., 10.],
            period: 200.,
        }
    }
}
impl Model {
    fn projected(&self, d: f64) -> f64 {
        let [long, periodic, _] = self.scales;
        let width = (4. * (PI * periodic / self.period).sin()).max(1e-10);
        let phase = (PI * d / self.period).sin() / width;
        self.amplitudes[0].powi(2) * (-0.5 * (d / long).powi(2)).exp()
            + self.amplitudes[1].powi(2) * (-2. * phase.powi(2)).exp()
    }
    fn training(&self, d: f64) -> f64 {
        self.projected(d) + self.amplitudes[2].powi(2) * (-0.5 * (d / self.scales[2]).powi(2)).exp()
    }
    pub(super) fn difference(
        &self,
        points: impl Iterator<Item = Point>,
        limit: usize,
        target: f64,
        start: f64,
        end: f64,
    ) -> Option<f64> {
        let mut data: Vec<_> = points.collect();
        if data.len() > limit {
            data.sort_by_cached_key(|p| std::cmp::Reverse(self.training(p.t - target).to_bits()));
            data.truncate(limit);
        }
        let n = data.len();
        if n < 2 {
            return None;
        }
        let mut k = DMatrix::from_fn(n, n, |i, j| self.training(data[i].t - data[j].t));
        for (i, p) in data.iter().enumerate() {
            k[(i, i)] += p.variance;
        }
        // Solve for the observations and both affine basis vectors together.
        // Centering time keeps the two-column regression stable late at night.
        let ones = nalgebra::DVector::from_element(n, 1.);
        let time = nalgebra::DVector::from_iterator(n, data.iter().map(|p| p.t - target));
        let y = nalgebra::DVector::from_iterator(n, data.iter().map(|p| p.error));
        let basis = DMatrix::from_columns(&[ones, time]);
        let chol = k.cholesky()?;
        let inv_basis = chol.solve(&basis);
        let alpha = chol.solve(&y);
        let normal = basis.transpose() * &inv_basis;
        let beta = normal
            .cholesky()?
            .solve(&(basis.transpose() * alpha.clone()));
        let residual = alpha - inv_basis * &beta;
        let mut delta = (end - start) * beta[1];
        for (p, w) in data.iter().zip(residual.iter()) {
            delta += w * (self.projected(p.t - end) - self.projected(p.t - start));
        }
        delta.is_finite().then_some(delta)
    }
}
