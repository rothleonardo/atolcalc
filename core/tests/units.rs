use atolcalc_core::Session;
use atolcalc_core::units::{CATEGORIES, Category, Unit, convert};

fn category(id: &str) -> &'static Category {
    CATEGORIES
        .iter()
        .find(|c| c.id == id)
        .unwrap_or_else(|| panic!("{id}"))
}

fn unit(c: &Category, id: &str) -> &'static Unit {
    c.units
        .iter()
        .find(|u| u.id == id)
        .unwrap_or_else(|| panic!("{} {id}", c.id))
}

#[test]
fn known_conversions() {
    let mut s = Session::new();
    for (c, f, t, v, r) in [
        ("length", "mi", "km", "1", "1.609344"),
        ("length", "in", "cm", "1", "2.54"),
        ("mass", "lb", "kg", "10", "4.5359237"),
        ("temperature", "c", "f", "100", "212"),
        ("temperature", "f", "c", "-40", "-40"),
        ("temperature", "f", "c", "32", "0"),
        ("temperature", "c", "k", "0", "273.15"),
        ("data", "gib", "mb", "1", "1073.741824"),
        ("angle", "deg", "rad", "180", "3.14159265359"),
        ("speed", "kmh", "ms", "36", "10"),
        ("time", "h", "min", "1.5", "90"),
        ("length", "km", "mm", "1e20", "1e26"),
        ("mass", "mg", "t", "1", "0.000000001"),
    ] {
        let c = category(c);
        let value = s.value(v).unwrap();
        let out = convert(s.engine(), &value, unit(c, f), unit(c, t)).unwrap();
        assert_eq!(s.show(&out), r, "{v} {f} {t}");
    }
}

#[test]
fn every_unit_round_trips() {
    let mut s = Session::new();
    let seven = s.value("7").unwrap();
    for c in CATEGORIES {
        for a in c.units {
            for b in c.units {
                let there = convert(s.engine(), &seven, a, b).unwrap();
                let back = convert(s.engine(), &there, b, a).unwrap();
                assert_eq!(s.show(&back), "7", "{} {} {}", c.id, a.id, b.id);
            }
        }
    }
}

#[test]
fn ids_are_unique_and_all_categories_present() {
    let ids: Vec<_> = CATEGORIES.iter().map(|c| c.id).collect();
    assert_eq!(
        ids,
        [
            "length",
            "mass",
            "volume",
            "area",
            "temperature",
            "time",
            "speed",
            "data",
            "energy",
            "power",
            "pressure",
            "angle"
        ]
    );
    for c in CATEGORIES {
        let mut units: Vec<_> = c.units.iter().map(|u| u.id).collect();
        units.sort_unstable();
        units.dedup();
        assert_eq!(units.len(), c.units.len(), "{}", c.id);
        assert_ne!(c.default.0, c.default.1);
        unit(c, c.default.0);
        unit(c, c.default.1);
    }
}
