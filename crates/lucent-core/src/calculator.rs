#[derive(Debug, Clone)]
pub struct Calculation {
    pub expression: String,
    pub result: String,
    pub description: String,
}

fn format_number(value: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }

    if value.abs() >= 1e12 || value.abs() < 1e-8 {
        return format!("{value:.8e}");
    }

    let text = format!("{value:.10}");

    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn evaluate(expression: &str) -> Option<f64> {
    let expression = expression
        .replace('×', "*")
        .replace('÷', "/")
        .replace('−', "-")
        .replace('π', "pi")
        .replace('√', "sqrt");

    let mut context = meval::Context::new();

    context.func("log10", |x| x.log10());
    context.func("log2", |x| x.log2());
    context.func("deg", |x| x.to_degrees());
    context.func("rad", |x| x.to_radians());

    let result = meval::eval_str_with_context(&expression, &context).ok()?;

    result.is_finite().then_some(result)
}

pub fn calculate(query: &str) -> Option<Calculation> {
    let query = query.trim();

    if query.is_empty() || query.len() > 256 {
        return None;
    }

    let normalized = query.to_lowercase();

    if let Some(result) = convert(&normalized) {
        return Some(result);
    }

    if let Some((percentage, number)) = normalized.split_once("% of ") {
        let percentage = evaluate(percentage.trim())?;
        let number = evaluate(number.trim())?;

        let result = percentage * number / 100.0;

        if !result.is_finite() {
            return None;
        }

        return Some(Calculation {
            expression: query.into(),
            result: format_number(result),
            description: "Percentage".into(),
        });
    }

    if let Some(value) = normalized.strip_suffix('%') {
        let result = evaluate(value.trim())? / 100.0;

        return Some(Calculation {
            expression: query.into(),
            result: format_number(result),
            description: "Percentage".into(),
        });
    }

    let explicit = normalized.starts_with('=');

    let expression = normalized.trim_start_matches('=').trim();

    let looks_mathematical = explicit
        || expression.contains(['+', '-', '*', '/', '^'])
        || expression.contains(['(', ')', '×', '÷', '√'])
        || matches!(expression, "pi" | "e" | "π");

    if !looks_mathematical {
        return None;
    }

    let value = evaluate(expression)?;

    Some(Calculation {
        expression: query.into(),
        result: format_number(value),
        description: "Calculator".into(),
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dimension {
    Length,
    Mass,
    Time,
    Temperature,
    Speed,
    Storage,
    Area,
    Volume,
    Angle,
}

#[derive(Clone, Copy)]
struct Unit {
    dimension: Dimension,
    scale: f64,
    offset: f64,
    symbol: &'static str,
}

fn unit(dimension: Dimension, scale: f64, symbol: &'static str) -> Unit {
    Unit {
        dimension,
        scale,
        offset: 0.0,
        symbol,
    }
}

fn find_unit(name: &str) -> Option<Unit> {
    use Dimension::*;

    let name = name.trim().to_lowercase();

    Some(match name.as_str() {
        "mm" | "millimeter" | "millimeters" => unit(Length, 0.001, "mm"),

        "cm" | "centimeter" | "centimeters" => unit(Length, 0.01, "cm"),

        "m" | "meter" | "meters" | "metre" | "metres" => unit(Length, 1.0, "m"),

        "km" | "kilometer" | "kilometers" => unit(Length, 1000.0, "km"),

        "in" | "inch" | "inches" => unit(Length, 0.0254, "in"),

        "ft" | "foot" | "feet" => unit(Length, 0.3048, "ft"),

        "yd" | "yard" | "yards" => unit(Length, 0.9144, "yd"),

        "mi" | "mile" | "miles" => unit(Length, 1609.344, "mi"),

        "mg" | "milligrams" => unit(Mass, 0.000001, "mg"),

        "g" | "gram" | "grams" => unit(Mass, 0.001, "g"),

        "kg" | "kilogram" | "kilograms" => unit(Mass, 1.0, "kg"),

        "lb" | "lbs" | "pound" | "pounds" => unit(Mass, 0.45359237, "lb"),

        "oz" | "ounce" | "ounces" => unit(Mass, 0.028349523125, "oz"),

        "tonne" | "tonnes" => unit(Mass, 1000.0, "t"),

        "ms" | "milliseconds" => unit(Time, 0.001, "ms"),

        "s" | "sec" | "second" | "seconds" => unit(Time, 1.0, "s"),

        "min" | "minute" | "minutes" => unit(Time, 60.0, "min"),

        "h" | "hr" | "hrs" | "hour" | "hours" => unit(Time, 3600.0, "h"),

        "day" | "days" => unit(Time, 86400.0, "days"),

        "week" | "weeks" => unit(Time, 604800.0, "weeks"),

        "c" | "°c" | "celsius" => Unit {
            dimension: Temperature,
            scale: 1.0,
            offset: 273.15,
            symbol: "°C",
        },

        "f" | "°f" | "fahrenheit" => Unit {
            dimension: Temperature,
            scale: 5.0 / 9.0,
            offset: 459.67 * 5.0 / 9.0,
            symbol: "°F",
        },

        "k" | "kelvin" => unit(Temperature, 1.0, "K"),

        "m/s" => unit(Speed, 1.0, "m/s"),

        "km/h" | "kmph" | "kph" => unit(Speed, 1.0 / 3.6, "km/h"),

        "mph" => unit(Speed, 0.44704, "mph"),

        "b" | "byte" | "bytes" => unit(Storage, 1.0, "B"),

        "kb" => unit(Storage, 1000.0, "KB"),

        "mb" => unit(Storage, 1e6, "MB"),

        "gb" => unit(Storage, 1e9, "GB"),

        "tb" => unit(Storage, 1e12, "TB"),

        "kib" => unit(Storage, 1024.0, "KiB"),

        "mib" => unit(Storage, 1048576.0, "MiB"),

        "gib" => unit(Storage, 1073741824.0, "GiB"),

        "tib" => unit(Storage, 1099511627776.0, "TiB"),

        "m2" | "m²" | "sqm" => unit(Area, 1.0, "m²"),

        "ft2" | "ft²" | "sqft" => unit(Area, 0.09290304, "ft²"),

        "acre" | "acres" => unit(Area, 4046.8564224, "acres"),

        "hectare" | "hectares" => unit(Area, 10000.0, "ha"),

        "ml" | "milliliters" => unit(Volume, 0.001, "mL"),

        "l" | "liter" | "liters" | "litres" => unit(Volume, 1.0, "L"),

        "gallon" | "gallons" | "us gal" => unit(Volume, 3.785411784, "US gal"),

        "deg" | "degree" | "degrees" => unit(Angle, std::f64::consts::PI / 180.0, "°"),

        "rad" | "radian" | "radians" => unit(Angle, 1.0, "rad"),

        _ => return None,
    })
}

fn convert(query: &str) -> Option<Calculation> {
    let (left, right) = query
        .split_once(" to ")
        .or_else(|| query.split_once(" in "))?;

    let target = find_unit(right)?;

    let mut source = None;

    for (index, character) in left.char_indices() {
        if character.is_whitespace() {
            let value = left[..index].trim();
            let name = left[index..].trim();

            if let Some(found) = find_unit(name) {
                source = Some((evaluate(value)?, found));
                break;
            }
        }
    }

    if source.is_none() {
        let index = left
            .char_indices()
            .find(|(_, c)| c.is_alphabetic() || *c == '°')?
            .0;

        let value = evaluate(left[..index].trim())?;

        let found = find_unit(left[index..].trim())?;

        source = Some((value, found));
    }

    let (value, source) = source?;

    if source.dimension != target.dimension {
        return None;
    }

    let base = value * source.scale + source.offset;

    if source.dimension == Dimension::Temperature && base < 0.0 {
        return None;
    }

    let result = (base - target.offset) / target.scale;

    if !result.is_finite() {
        return None;
    }

    Some(Calculation {
        expression: query.into(),

        result: format!("{} {}", format_number(result), target.symbol,),

        description: "Unit Conversion".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic() {
        assert_eq!(calculate("25*48").unwrap().result, "1200",);
    }

    #[test]
    fn scientific() {
        assert_eq!(calculate("sqrt(144)").unwrap().result, "12",);
    }

    #[test]
    fn percentage() {
        assert_eq!(calculate("15% of 2500").unwrap().result, "375",);
    }

    #[test]
    fn temperature() {
        assert_eq!(calculate("32 f to c").unwrap().result, "0 °C",);
    }

    #[test]
    fn storage() {
        assert_eq!(calculate("8 gb to mb").unwrap().result, "8000 MB",);

        assert_eq!(calculate("8 gib to mib").unwrap().result, "8192 MiB",);
    }

    #[test]
    fn invalid_conversion() {
        assert!(calculate("5 kg to km").is_none());
    }

    #[test]
    fn normal_app_search() {
        assert!(calculate("chrome").is_none());
    }
}
