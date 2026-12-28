/// Prefix of the symbols private to one document.
pub const LOCAL_PREFIX: &str = "local ";
/// Bit of `symbol_roles` marking a definition.
pub const DEFINITION_ROLE: u64 = 0x1;
/// Endings of parameter and type parameter descriptors, which are not graph nodes.
pub const PARAMETER_ENDINGS: [char; 2] = [')', ']'];
/// Ending of a method descriptor.
pub const METHOD_ENDING: &str = ").";
/// Characters closing a descriptor, before which its name ends.
pub const DESCRIPTOR_DELIMITERS: [char; 8] = ['/', '#', '.', ':', '!', ']', ')', ' '];
/// Quote around a descriptor name holding special characters.
pub const NAME_QUOTE: char = '`';
/// Node kind by descriptor ending, when the indexer declares none.
pub const ENDING_KINDS: &[(&str, &str)] = &[
    (METHOD_ENDING, "method"),
    ("#", "type"),
    ("/", "namespace"),
    (".", "term"),
    ("!", "macro"),
];
/// Node kind of a class, the target of an inheritance.
pub const CLASS_KIND: &str = "class";
/// Names of the `SymbolInformation.Kind` values kept by the graph.
pub const SYMBOL_KINDS: &[(u64, &str)] = &[
    (7, CLASS_KIND),
    (8, "constant"),
    (9, "constructor"),
    (11, "enum"),
    (12, "enum_member"),
    (13, "event"),
    (15, "field"),
    (17, "function"),
    (21, "interface"),
    (26, "method"),
    (29, "module"),
    (30, "namespace"),
    (41, "property"),
    (49, "struct"),
    (53, "trait"),
    (54, "type"),
    (55, "type_alias"),
    (61, "variable"),
];

/// Protobuf wire type of a varint.
pub const WIRE_VARINT: u64 = 0;
/// Protobuf wire type of eight fixed bytes.
pub const WIRE_FIXED64: u64 = 1;
/// Protobuf wire type of a length-delimited value.
pub const WIRE_LENGTH: u64 = 2;
/// Protobuf wire type of four fixed bytes.
pub const WIRE_FIXED32: u64 = 5;

pub const INDEX_DOCUMENTS: u64 = 2;
pub const DOCUMENT_PATH: u64 = 1;
pub const DOCUMENT_OCCURRENCES: u64 = 2;
pub const DOCUMENT_SYMBOLS: u64 = 3;
pub const DOCUMENT_TEXT: u64 = 5;
pub const SYMBOL_NAME: u64 = 1;
pub const SYMBOL_RELATIONSHIPS: u64 = 4;
pub const SYMBOL_KIND: u64 = 5;
pub const SYMBOL_DISPLAY_NAME: u64 = 6;
pub const SYMBOL_SIGNATURE: u64 = 7;
pub const RELATIONSHIP_SYMBOL: u64 = 1;
pub const RELATIONSHIP_IS_REFERENCE: u64 = 2;
pub const RELATIONSHIP_IS_IMPLEMENTATION: u64 = 3;
pub const RELATIONSHIP_IS_TYPE_DEFINITION: u64 = 4;
pub const RELATIONSHIP_IS_DEFINITION: u64 = 5;
pub const OCCURRENCE_RANGE: u64 = 1;
pub const OCCURRENCE_SYMBOL: u64 = 2;
pub const OCCURRENCE_ROLES: u64 = 3;
pub const OCCURRENCE_ENCLOSING_RANGE: u64 = 7;
pub const OCCURRENCE_SINGLE_LINE_RANGE: u64 = 8;
pub const OCCURRENCE_MULTI_LINE_RANGE: u64 = 9;
pub const OCCURRENCE_SINGLE_LINE_ENCLOSING: u64 = 10;
pub const OCCURRENCE_MULTI_LINE_ENCLOSING: u64 = 11;
pub const RANGE_START_LINE: u64 = 1;
pub const RANGE_END_LINE: u64 = 3;
