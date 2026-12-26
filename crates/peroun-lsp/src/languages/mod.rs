use crate::table::Row;

pub mod python;

/// Every language the editor knows, in the order the settings show them.
pub fn rows() -> Vec<Row> {
    vec![python::row()]
}
