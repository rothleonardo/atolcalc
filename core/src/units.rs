//! Unit conversion. A unit maps to its category's base unit as
//! `base = (value + offset) * factor`; both are written as exact expressions.

use crate::eval::{add, div, mul};
use crate::{AngleUnit, CalcError, Engine, Env, Number, Stmt, parse};
use std::collections::BTreeMap;

pub struct Unit {
    pub id: &'static str,
    pub symbol: &'static str,
    pub factor: &'static str,
    pub offset: &'static str,
}

pub struct Category {
    pub id: &'static str,
    /// The units selected the first time.
    pub default: (&'static str, &'static str),
    pub units: &'static [Unit],
}

const fn unit(id: &'static str, symbol: &'static str, factor: &'static str) -> Unit {
    Unit {
        id,
        symbol,
        factor,
        offset: "0",
    }
}

const fn offset(
    id: &'static str,
    symbol: &'static str,
    factor: &'static str,
    offset: &'static str,
) -> Unit {
    Unit {
        id,
        symbol,
        factor,
        offset,
    }
}

pub const CATEGORIES: &[Category] = &[
    Category {
        id: "length",
        default: ("km", "mi"),
        units: &[
            unit("mm", "mm", "0.001"),
            unit("cm", "cm", "0.01"),
            unit("m", "m", "1"),
            unit("km", "km", "1000"),
            unit("in", "in", "0.0254"),
            unit("ft", "ft", "0.3048"),
            unit("yd", "yd", "0.9144"),
            unit("mi", "mi", "1609.344"),
            unit("nmi", "nmi", "1852"),
        ],
    },
    Category {
        id: "mass",
        default: ("kg", "lb"),
        units: &[
            unit("mg", "mg", "1e-6"),
            unit("g", "g", "0.001"),
            unit("kg", "kg", "1"),
            unit("t", "t", "1000"),
            unit("oz", "oz", "0.028349523125"),
            unit("lb", "lb", "0.45359237"),
            unit("st", "st", "6.35029318"),
        ],
    },
    Category {
        id: "volume",
        default: ("l", "galus"),
        units: &[
            unit("ml", "mL", "0.001"),
            unit("l", "L", "1"),
            unit("m3", "m³", "1000"),
            unit("tsp", "tsp", "0.00492892159375"),
            unit("tbsp", "tbsp", "0.01478676478125"),
            unit("cup", "cup", "0.2365882365"),
            unit("floz", "fl oz", "0.0295735295625"),
            unit("galus", "gal US", "3.785411784"),
            unit("galuk", "gal UK", "4.54609"),
        ],
    },
    Category {
        id: "area",
        default: ("m2", "ft2"),
        units: &[
            unit("cm2", "cm²", "0.0001"),
            unit("m2", "m²", "1"),
            unit("ha", "ha", "10000"),
            unit("km2", "km²", "1000000"),
            unit("in2", "in²", "0.00064516"),
            unit("ft2", "ft²", "0.09290304"),
            unit("ac", "ac", "4046.8564224"),
            unit("mi2", "mi²", "2589988.110336"),
        ],
    },
    Category {
        id: "temperature",
        default: ("c", "f"),
        units: &[
            offset("c", "°C", "1", "273.15"),
            offset("f", "°F", "5/9", "459.67"),
            unit("k", "K", "1"),
        ],
    },
    Category {
        id: "time",
        default: ("h", "min"),
        units: &[
            unit("ms", "ms", "0.001"),
            unit("s", "s", "1"),
            unit("min", "min", "60"),
            unit("h", "h", "3600"),
            unit("d", "d", "86400"),
            unit("wk", "wk", "604800"),
            unit("mo", "mo", "2629800"),
            unit("yr", "yr", "31557600"),
        ],
    },
    Category {
        id: "speed",
        default: ("kmh", "mph"),
        units: &[
            unit("ms", "m/s", "1"),
            unit("kmh", "km/h", "1/3.6"),
            unit("mph", "mph", "0.44704"),
            unit("kn", "kn", "1852/3600"),
            unit("fts", "ft/s", "0.3048"),
        ],
    },
    Category {
        id: "data",
        default: ("gb", "gib"),
        units: &[
            unit("bit", "bit", "1/8"),
            unit("b", "B", "1"),
            unit("kb", "kB", "1e3"),
            unit("mb", "MB", "1e6"),
            unit("gb", "GB", "1e9"),
            unit("tb", "TB", "1e12"),
            unit("kib", "KiB", "1024"),
            unit("mib", "MiB", "1024^2"),
            unit("gib", "GiB", "1024^3"),
            unit("tib", "TiB", "1024^4"),
            unit("mbit", "Mbit", "1e6/8"),
            unit("gbit", "Gbit", "1e9/8"),
        ],
    },
    Category {
        id: "energy",
        default: ("kj", "kcal"),
        units: &[
            unit("j", "J", "1"),
            unit("kj", "kJ", "1000"),
            unit("cal", "cal", "4.184"),
            unit("kcal", "kcal", "4184"),
            unit("wh", "Wh", "3600"),
            unit("kwh", "kWh", "3600000"),
            unit("ev", "eV", "1.602176634e-19"),
            unit("btu", "BTU", "1055.05585262"),
        ],
    },
    Category {
        id: "power",
        default: ("kw", "hp"),
        units: &[
            unit("w", "W", "1"),
            unit("kw", "kW", "1000"),
            unit("mw", "MW", "1e6"),
            unit("hp", "hp", "745.69987158227022"),
            unit("cv", "cv", "735.49875"),
        ],
    },
    Category {
        id: "pressure",
        default: ("bar", "psi"),
        units: &[
            unit("pa", "Pa", "1"),
            unit("kpa", "kPa", "1000"),
            unit("mpa", "MPa", "1e6"),
            unit("bar", "bar", "1e5"),
            unit("atm", "atm", "101325"),
            unit("psi", "psi", "4.4482216152605/0.00064516"),
            unit("mmhg", "mmHg", "133.322387415"),
            unit("inhg", "inHg", "3386.388640341"),
        ],
    },
    Category {
        id: "angle",
        default: ("deg", "rad"),
        units: &[
            unit("rad", "rad", "1"),
            unit("deg", "°", "pi/180"),
            unit("grad", "grad", "pi/200"),
            unit("rev", "rev", "2pi"),
        ],
    },
];

fn constant(engine: &mut Engine, text: &str) -> Result<Number, CalcError> {
    let Stmt::Expr(expr) = parse(text)? else {
        return Err(CalcError::Syntax);
    };
    let vars = BTreeMap::new();
    let env = Env {
        angle: AngleUnit::Radians,
        vars: &vars,
        pins: &vars,
    };
    engine.eval(&expr, &env)
}

/// Converts with units given as `(factor, offset)` expressions.
pub fn convert_with(
    engine: &mut Engine,
    value: &Number,
    from: (&str, &str),
    to: (&str, &str),
) -> Result<Number, CalcError> {
    let base = add(value, &constant(engine, from.1)?)?;
    let base = mul(&base, &constant(engine, from.0)?)?;
    let scaled = div(&base, &constant(engine, to.0)?)?;
    add(&scaled, &constant(engine, to.1)?.neg())
}

pub fn convert(
    engine: &mut Engine,
    value: &Number,
    from: &Unit,
    to: &Unit,
) -> Result<Number, CalcError> {
    convert_with(
        engine,
        value,
        (from.factor, from.offset),
        (to.factor, to.offset),
    )
}
