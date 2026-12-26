use crate::table::Row;

pub mod cpp;
pub mod csharp;
pub mod css;
pub mod html;
pub mod json;
pub mod python;
pub mod rust;
pub mod typescript;

/// Every language the editor knows, in the order the settings show them.
pub fn rows() -> Vec<Row> {
    vec![
        python::row(),
        typescript::row(),
        html::row(),
        css::row(),
        json::row(),
        csharp::row(),
        rust::row(),
        cpp::row(),
    ]
}
