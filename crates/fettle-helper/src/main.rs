//! fettle-helper: started elevated only when a feature needs admin rights.
//! M0 ships the probe mode used by the Dell spike; the pipe server lands in M2.

use serde::Deserialize;
use wmi::WMIConnection;

#[derive(Deserialize, Debug)]
#[serde(rename = "EnumerationAttribute")]
#[serde(rename_all = "PascalCase")]
struct EnumerationAttribute {
    attribute_name: String,
    current_value: String,
    possible_value: Option<Vec<String>>,
}

#[derive(Deserialize, Debug)]
#[serde(rename = "IntegerAttribute")]
#[serde(rename_all = "PascalCase")]
struct IntegerAttribute {
    attribute_name: String,
    current_value: i64,
    lower_bound: Option<i64>,
    upper_bound: Option<i64>,
}

#[derive(Deserialize, Debug)]
#[serde(rename = "PasswordObject")]
#[serde(rename_all = "PascalCase")]
struct PasswordObject {
    name_id: String,
    is_password_set: u32,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--probe-dell") {
        probe_dell();
        return;
    }
    eprintln!(
        "fettle-helper {} (protocol {}): pipe server not built yet",
        env!("CARGO_PKG_VERSION"),
        fettle_proto::PROTOCOL_VERSION
    );
    std::process::exit(2);
}

/// Prints what the Dell BIOS WMI interface exposes about battery charging.
fn probe_dell() {
    let con = match WMIConnection::with_namespace_path(r"root\dcim\sysman\biosattributes") {
        Ok(c) => c,
        Err(e) => {
            println!("biosattributes namespace: unavailable ({e})");
            return;
        }
    };

    match con.raw_query::<EnumerationAttribute>("SELECT AttributeName, CurrentValue, PossibleValue FROM EnumerationAttribute") {
        Ok(rows) => {
            for r in rows.iter().filter(|r| is_battery(&r.attribute_name)) {
                println!("enum {} = {} (possible: {:?})", r.attribute_name, r.current_value, r.possible_value);
            }
        }
        Err(e) => println!("EnumerationAttribute: {e}"),
    }

    match con.raw_query::<IntegerAttribute>("SELECT AttributeName, CurrentValue, LowerBound, UpperBound FROM IntegerAttribute") {
        Ok(rows) => {
            for r in rows.iter().filter(|r| is_battery(&r.attribute_name)) {
                println!("int {} = {} ({:?}..{:?})", r.attribute_name, r.current_value, r.lower_bound, r.upper_bound);
            }
        }
        Err(e) => println!("IntegerAttribute: {e}"),
    }

    match WMIConnection::with_namespace_path(r"root\dcim\sysman\wmisecurity")
        .and_then(|c| c.raw_query::<PasswordObject>("SELECT NameId, IsPasswordSet FROM PasswordObject"))
    {
        Ok(rows) => {
            for r in rows {
                println!("password {} set={}", r.name_id, r.is_password_set == 1);
            }
        }
        Err(e) => println!("PasswordObject: {e}"),
    }
}

fn is_battery(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.contains("batt") || n.contains("charge")
}
