//! Double-double arithmetic (about 32 significant digits) for the decay
//! propagator. Decay constants of one chain span more than twenty orders of
//! magnitude, so a plain `f64` matrix exponential would leave rounding noise in
//! the small descendant populations. Only `+`, `*` and exact scaling are used;
//! every operation is a deterministic IEEE-754 sequence.

#[derive(Clone, Copy, Debug)]
pub(super) struct Dd {
    pub hi: f64,
    pub lo: f64,
}

fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let s = a + b;
    let bb = s - a;
    (s, (a - (s - bb)) + (b - bb))
}

fn quick_two_sum(a: f64, b: f64) -> (f64, f64) {
    let s = a + b;
    (s, b - (s - a))
}

fn two_prod(a: f64, b: f64) -> (f64, f64) {
    let p = a * b;
    (p, a.mul_add(b, -p))
}

impl Dd {
    pub const ZERO: Dd = Dd { hi: 0.0, lo: 0.0 };
    pub const ONE: Dd = Dd { hi: 1.0, lo: 0.0 };

    pub fn new(x: f64) -> Dd {
        Dd { hi: x, lo: 0.0 }
    }

    pub fn is_zero(self) -> bool {
        self.hi == 0.0 && self.lo == 0.0
    }

    pub fn add(self, o: Dd) -> Dd {
        let (s, e) = two_sum(self.hi, o.hi);
        let (t, f) = two_sum(self.lo, o.lo);
        let (s, e) = quick_two_sum(s, e + t);
        let (s, e) = quick_two_sum(s, e + f);
        Dd { hi: s, lo: e }
    }

    pub fn neg(self) -> Dd {
        Dd {
            hi: -self.hi,
            lo: -self.lo,
        }
    }

    pub fn mul(self, o: Dd) -> Dd {
        let (p, e) = two_prod(self.hi, o.hi);
        let e = e + (self.hi * o.lo + self.lo * o.hi);
        let (hi, lo) = quick_two_sum(p, e);
        Dd { hi, lo }
    }

    /// Exact multiplication by a power of two.
    pub fn scale(self, factor: f64) -> Dd {
        Dd {
            hi: self.hi * factor,
            lo: self.lo * factor,
        }
    }

    /// Division by a small positive integer.
    pub fn div_int(self, k: f64) -> Dd {
        let q1 = self.hi / k;
        let (p, e) = two_prod(q1, k);
        let r = self.add(Dd { hi: -p, lo: -e });
        let q2 = r.hi / k;
        let (hi, lo) = quick_two_sum(q1, q2);
        Dd { hi, lo }
    }
}

fn identity(n: usize) -> Vec<Dd> {
    let mut m = vec![Dd::ZERO; n * n];
    for i in 0..n {
        m[i * n + i] = Dd::ONE;
    }
    m
}

fn matmul(a: &[Dd], b: &[Dd], n: usize) -> Vec<Dd> {
    let mut c = vec![Dd::ZERO; n * n];
    for i in 0..n {
        for k in 0..n {
            let aik = a[i * n + k];
            if aik.is_zero() {
                continue;
            }
            for j in 0..n {
                let bkj = b[k * n + j];
                if bkj.is_zero() {
                    continue;
                }
                c[i * n + j] = c[i * n + j].add(aik.mul(bkj));
            }
        }
    }
    c
}

/// `exp(a)` by scaling and squaring with a Taylor series, in double-double.
/// `a` is `n * n`, row-major. A generator matrix times a duration is a
/// contraction in the 1-norm, so the repeated squaring does not amplify error.
pub(super) fn expm(a: &[Dd], n: usize) -> Vec<Dd> {
    let mut norm = 0.0_f64;
    for j in 0..n {
        let mut s = 0.0;
        for i in 0..n {
            s += a[i * n + j].hi.abs();
        }
        norm = norm.max(s);
    }
    let mut squarings = 0_i32;
    let mut scale = 1.0_f64;
    while norm * scale > 0.25 {
        scale *= 0.5;
        squarings += 1;
    }
    let x: Vec<Dd> = a.iter().map(|v| v.scale(scale)).collect();
    let mut sum = identity(n);
    let mut term = identity(n);
    for k in 1..=80 {
        term = matmul(&term, &x, n);
        let inv = f64::from(k);
        let mut biggest = 0.0_f64;
        for t in term.iter_mut() {
            *t = t.div_int(inv);
            biggest = biggest.max(t.hi.abs());
        }
        for (s, t) in sum.iter_mut().zip(&term) {
            *s = s.add(*t);
        }
        if biggest < 1e-40 {
            break;
        }
    }
    for _ in 0..squarings {
        sum = matmul(&sum, &sum, n);
    }
    sum
}
