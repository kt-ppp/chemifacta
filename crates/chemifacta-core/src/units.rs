//! SI-valued quantities. Raw arithmetic follows IEEE 754; domain boundaries
//! (for example [`crate::mixture::Mixture`]) reject nonfinite/invalid values.
//!
//! Different dimensions cannot be added:
//! ```compile_fail
//! use chemifacta_core::units::{Mass, AmountOfSubstance};
//! let invalid = Mass(1.0) + AmountOfSubstance(1.0);
//! ```

use std::ops::{Add, AddAssign, Div, Mul, Sub, SubAssign};

macro_rules! quantity {
    ($name:ident, $unit:literal) => {
        #[doc = concat!("Quantity in ", $unit, ".")]
        #[derive(Debug, Default, Clone, Copy, PartialEq, PartialOrd)]
        pub struct $name(pub f64);

        impl Add for $name {
            type Output = Self;
            fn add(self, rhs: Self) -> Self {
                Self(self.0 + rhs.0)
            }
        }
        impl Sub for $name {
            type Output = Self;
            fn sub(self, rhs: Self) -> Self {
                Self(self.0 - rhs.0)
            }
        }
        impl AddAssign for $name {
            fn add_assign(&mut self, rhs: Self) {
                self.0 += rhs.0;
            }
        }
        impl SubAssign for $name {
            fn sub_assign(&mut self, rhs: Self) {
                self.0 -= rhs.0;
            }
        }
        impl Mul<f64> for $name {
            type Output = Self;
            fn mul(self, rhs: f64) -> Self {
                Self(self.0 * rhs)
            }
        }
        impl Mul<$name> for f64 {
            type Output = $name;
            fn mul(self, rhs: $name) -> $name {
                rhs * self
            }
        }
        impl Div<f64> for $name {
            type Output = Self;
            fn div(self, rhs: f64) -> Self {
                Self(self.0 / rhs)
            }
        }
    };
}

quantity!(AmountOfSubstance, "mol");
quantity!(Mass, "kg");
quantity!(Temperature, "K");
quantity!(Pressure, "Pa");
quantity!(Energy, "J");
quantity!(Volume, "m³");
quantity!(Charge, "C");
quantity!(MolarMass, "kg/mol");

/// Explicit dimension-changing operation: mol × kg/mol → kg.
pub fn mass_from_amount(amount: AmountOfSubstance, molar_mass: MolarMass) -> Mass {
    Mass(amount.0 * molar_mass.0)
}

/// Exact SI definition: N_A × elementary charge (2019 SI), in C/mol.
/// Source: <https://www.bipm.org/en/publications/si-brochure>.
pub const FARADAY_CONSTANT_C_PER_MOL: f64 = 96_485.332_123_310_01;

/// `charge_number` is the integer charge per formula unit, in elementary charges.
pub fn charge_from_amount(amount: AmountOfSubstance, charge_number: i32) -> Charge {
    Charge(amount.0 * f64::from(charge_number) * FARADAY_CONSTANT_C_PER_MOL)
}
