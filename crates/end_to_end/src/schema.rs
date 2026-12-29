use std::collections::BTreeMap;

const SELECTION_PASSES_MAX: u32 = 6;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub arguments: BTreeMap<String, String>,
    pub kind: String,
}

pub struct Schema {
    pub types: BTreeMap<String, Vec<Field>>,
    pub selections: BTreeMap<String, String>,
}

pub fn bare_type_pure(kind: &str) -> &str {
    kind.trim_matches(['[', ']', '!'])
}

fn field_pure(line: &str) -> Option<Field> {
    let line = line.trim();
    let (name, rest) = match line.split_once('(') {
        Some((name, rest)) => (name, Some(rest)),
        None => (line.split_once(':')?.0, None),
    };
    let (arguments, kind) = match rest {
        Some(rest) => rest.rsplit_once("):")?,
        None => ("", line.split_once(':')?.1),
    };
    let arguments = arguments.split(", ").filter_map(|argument| {
        let (name, kind) = argument.split_once(": ")?;
        Some((name.to_owned(), kind.to_owned()))
    });
    Some(Field {
        name: name.to_owned(),
        arguments: arguments.collect(),
        kind: kind.trim().to_owned(),
    })
}

fn types_pure(sources: &[String]) -> BTreeMap<String, Vec<Field>> {
    let mut types = BTreeMap::<String, Vec<Field>>::new();
    let mut current: Option<String> = None;
    for line in sources.iter().flat_map(|source| source.lines()) {
        if let Some(rest) = line.strip_prefix("type ") {
            let name = rest.split([' ', '{']).next().unwrap_or_default();
            current = Some(name.to_owned());
        } else if line.starts_with('}') {
            current = None;
        } else if let (Some(name), Some(field)) = (&current, field_pure(line)) {
            let fields = types.entry(name.clone()).or_default();
            if !fields.contains(&field) {
                fields.push(field);
            }
        }
    }
    types
}

fn selection_pure(
    fields: &[Field],
    types: &BTreeMap<String, Vec<Field>>,
    known: &BTreeMap<String, String>,
) -> Option<String> {
    let mut parts = Vec::new();
    for field in fields {
        let kind = bare_type_pure(&field.kind);
        if types.contains_key(kind) {
            parts.push(format!("{} {}", field.name, known.get(kind)?));
        } else {
            parts.push(field.name.clone());
        }
    }
    Some(format!("{{ {} }}", parts.join(" ")))
}

pub fn schema_pure(sources: &[String]) -> Schema {
    let types = types_pure(sources);
    let mut selections = BTreeMap::new();
    for _ in 0..SELECTION_PASSES_MAX {
        for (name, fields) in &types {
            if let Some(selection) = selection_pure(fields, &types, &selections) {
                selections.insert(name.clone(), selection);
            }
        }
    }
    assert!(selections.len() == types.len());
    Schema { types, selections }
}

impl Schema {
    pub fn operation_pure(&self, name: &str) -> (&'static str, &Field) {
        let kinds = [
            ("query", "Query"),
            ("mutation", "Mutation"),
            ("subscription", "Subscription"),
        ];
        for (keyword, kind) in kinds {
            let mut fields = self.types[kind].iter();
            if let Some(field) = fields.find(|field| field.name == name) {
                return (keyword, field);
            }
        }
        panic!("the contract has no operation {name}");
    }

    pub fn operation_names_pure(&self) -> Vec<String> {
        let kinds = ["Query", "Mutation", "Subscription"];
        let fields = kinds.iter().flat_map(|kind| &self.types[*kind]);
        fields.map(|field| field.name.clone()).collect()
    }

    pub fn document_pure(&self, name: &str, arguments: &[&String]) -> String {
        let (keyword, field) = self.operation_pure(name);
        let kinds = arguments.iter().map(|argument| {
            let kind = field.arguments.get(*argument);
            let kind = kind.unwrap_or_else(|| panic!("{name} has no argument {argument}"));
            format!("${argument}: {kind}")
        });
        let kinds: Vec<String> = kinds.collect();
        let passed = arguments
            .iter()
            .map(|argument| format!("{argument}: ${argument}"));
        let passed: Vec<String> = passed.collect();
        let selection = self.selections.get(bare_type_pure(&field.kind));
        let selection = selection.map_or("", String::as_str);
        if kinds.is_empty() {
            return format!("{keyword} {{ {name} {selection} }}");
        }
        format!(
            "{keyword} ({}) {{ {name}({}) {selection} }}",
            kinds.join(", "),
            passed.join(", ")
        )
    }
}

fn is_boilerplate_pure(line: &str) -> bool {
    line.is_empty() || line.starts_with("directive ")
}

pub fn definitions_pure(source: &str) -> BTreeMap<String, Vec<String>> {
    let mut definitions = BTreeMap::<String, Vec<String>>::new();
    let mut current = String::new();
    let mut in_description = false;
    let mut in_link = false;
    for line in source.lines().map(str::trim) {
        if line.starts_with("\"\"\"") {
            in_description = !(in_description || line.len() > 5 && line.ends_with("\"\"\""));
            continue;
        }
        in_link |= line.starts_with("extend schema");
        if in_description || in_link || is_boilerplate_pure(line) {
            in_link &= !line.ends_with(')');
            continue;
        }
        if line.starts_with("scalar ") || line.ends_with('{') {
            current = line.trim_end_matches('{').trim().to_owned();
            definitions.entry(current.clone()).or_default();
        } else if line != "}" {
            let lines = definitions.get_mut(&current);
            lines.expect("fields follow a type").push(line.to_owned());
        }
    }
    definitions.values_mut().for_each(|lines| lines.sort());
    definitions
}
