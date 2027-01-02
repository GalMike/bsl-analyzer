//! The outer query of `ИЗ (...) КАК П` sees only the columns the nested query names.
//!
//! Every accepted reference below was run on 8.3.27.2490, and every rejected one is rejected
//! there with `Поле не найдено`.

use std::sync::Arc;

use bsl_metadata::{Attribute, AttributeType, Configuration, MdoType, MetadataObject};
use sdbl_hir::{lower_sdbl_to_hir, SdblDiagnostic};

fn configuration() -> Arc<Configuration> {
    let mut config = Configuration::new("TestConfig");
    let mut kinds = MetadataObject::new(MdoType::Catalog, "Виды");
    kinds.add_attribute(Attribute {
        name: "Артикул".into(),
        name_en: None,
        attr_type: AttributeType::Number { precision: 10, scale: 2 },
    });
    config.add_metadata_object(kinds);

    let mut goods = MetadataObject::new(MdoType::Catalog, "Товары");
    goods.add_attribute(Attribute {
        name: "Вид".into(),
        name_en: None,
        attr_type: AttributeType::Ref { mdo_type: MdoType::Catalog, name: "Виды".to_string() },
    });
    config.add_metadata_object(goods);
    Arc::new(config)
}

/// `(table, field, available columns)` of every `UnknownField`.
fn unknown(query: &str) -> Vec<(String, String, Vec<String>)> {
    let ast = parser::parse_sdbl(query);
    lower_sdbl_to_hir(&ast, Some(configuration()))
        .all_diagnostics()
        .filter_map(|diagnostic| match diagnostic {
            SdblDiagnostic::UnknownField { table_name, field_name, available_fields, .. } => {
                Some((table_name.clone(), field_name.clone(), available_fields.clone()))
            }
            _ => None,
        })
        .collect()
}

fn missing(field: &str, available: &[&str]) -> (String, String, Vec<String>) {
    let available = available.iter().map(|name| name.to_string()).collect();
    ("П".to_string(), field.to_string(), available)
}

fn outer(read: &str, inner: &str) -> String {
    format!("ВЫБРАТЬ {read} КАК Р ИЗ ({inner}) КАК П")
}

fn accepted(read: &str, inner: &str) {
    assert_eq!(unknown(&outer(read, inner)), [], "{read} from ({inner})");
}

#[test]
fn the_renamed_alias_of_a_nested_query_is_reported() {
    let query = "ВЫБРАТЬ
\tВложенный.Товар КАК Товар
ИЗ
\t(ВЫБРАТЬ ПЕРВЫЕ 1
\t\tТовары.Ссылка КАК КодТовара
\tИЗ
\t\tСправочник.Товары КАК Товары) КАК Вложенный";
    assert_eq!(
        unknown(query),
        [("Вложенный".to_string(), "Товар".to_string(), vec!["КодТовара".to_string()])]
    );
    assert_eq!(unknown(&query.replace("КАК КодТовара", "КАК Товар")), []);
}

#[test]
fn the_message_lists_the_available_columns() {
    let query = outer("П.Нет", "ВЫБРАТЬ Т.Ссылка КАК А, Т.Вид КАК Б ИЗ Справочник.Товары КАК Т");
    let ast = parser::parse_sdbl(&query);
    let messages: Vec<String> = lower_sdbl_to_hir(&ast, Some(configuration()))
        .all_diagnostics()
        .map(SdblDiagnostic::message)
        .collect();
    assert_eq!(messages, ["Поле 'Нет' не найдено в таблице 'П'. Доступные поля: А, Б"]);
}

#[test]
fn two_levels_of_nesting_report_the_level_that_lost_the_name() {
    let inner = "ВЫБРАТЬ М.А КАК Б ИЗ (ВЫБРАТЬ Т.Ссылка КАК А ИЗ Справочник.Товары КАК Т) КАК М";
    accepted("П.Б", inner);
    assert_eq!(unknown(&outer("П.А", inner)), [missing("А", &["Б"])]);
}

#[test]
fn a_column_without_an_alias_is_named_as_the_platform_names_it() {
    let goods = "ИЗ Справочник.Товары КАК Т";
    accepted("П.Ссылка", &format!("ВЫБРАТЬ Т.Ссылка {goods}"));
    accepted("П.ref", &format!("ВЫБРАТЬ Т.Ссылка {goods}"));
    accepted("П.Ссылка", &format!("ВЫБРАТЬ Т.Ref {goods}"));
    accepted("П.ВидАртикул", &format!("ВЫБРАТЬ Т.Вид.Артикул {goods}"));
    accepted("П.ссылка1", &format!("ВЫБРАТЬ Т.Ссылка, Т.Ссылка {goods}"));
    accepted("П.Вид1", &format!("ВЫБРАТЬ Т.Вид, Т.Ссылка КАК Вид {goods}"));
    accepted("П.Ссылка", "ВЫБРАТЬ Ссылка ИЗ Справочник.Товары");
    accepted("П.Ссылка", "ВЫБРАТЬ Справочник.Товары.Ссылка ИЗ Справочник.Товары");
}

#[test]
fn an_alias_answers_only_to_its_own_spelling() {
    let inner = "ВЫБРАТЬ Т.Ссылка КАК Ссылка ИЗ Справочник.Товары КАК Т";
    assert_eq!(unknown(&outer("П.Ref", inner)), [missing("Ref", &["Ссылка"])]);
}

#[test]
fn a_projection_that_is_not_fully_known_stays_silent() {
    let goods = "ИЗ Справочник.Товары КАК Т";
    for inner in [
        format!("ВЫБРАТЬ * {goods}"),
        format!("ВЫБРАТЬ Т.* {goods}"),
        format!("ВЫБРАТЬ Т.Ссылка, 1 {goods}"),
        format!("ВЫБРАТЬ (Т.Ссылка) {goods}"),
        // A dereference without an alias: its other spellings are not modelled.
        format!("ВЫБРАТЬ Т.Вид.Артикул {goods}"),
        "ВЫБРАТЬ Т.Ссылка ИЗ Справочник.НетТакого КАК Т".to_string(),
    ] {
        accepted("П.Нет", &inner);
    }
}

#[test]
fn the_first_part_of_a_union_names_the_columns() {
    let inner = "ВЫБРАТЬ Т.Ссылка КАК А ИЗ Справочник.Товары КАК Т \
                 ОБЪЕДИНИТЬ ВСЕ ВЫБРАТЬ Т.Ссылка КАК Б ИЗ Справочник.Товары КАК Т";
    accepted("П.А", inner);
    assert_eq!(unknown(&outer("П.Б", inner)), [missing("Б", &["А"])]);
}

#[test]
fn a_nested_query_on_the_right_of_a_join_is_checked() {
    let query = "SELECT П.Нет КАК Р FROM Справочник.Товары КАК Т LEFT JOIN \
                 (SELECT Т.Ссылка AS А FROM Справочник.Товары AS Т) AS П ON Т.Ссылка = П.а";
    assert_eq!(unknown(query), [missing("Нет", &["А"])]);
}

#[test]
fn a_temporary_table_names_its_columns_the_same_way() {
    let query = "ВЫБРАТЬ Т.Вид.Артикул, Т.Ссылка, Т.Ссылка ПОМЕСТИТЬ ВТ \
                 ИЗ Справочник.Товары КАК Т;\n\
                 ВЫБРАТЬ П.ВидАртикул, П.Ссылка1 ИЗ ВТ КАК П";
    assert_eq!(unknown(query), []);
}
