//! The reference values behind `tests/fixtures/`.
//!
//! This file is compiled twice: by the test suite of this crate and by the
//! isolated `tools/fixture-gen` crate, which encodes every value with the real
//! bincode 1.3.3. Keeping one definition guarantees both sides agree on what
//! each fixture contains.
//!
//! Adding a case is fine; changing or removing an existing one invalidates a
//! committed fixture and is not allowed (see `tools/fixture-gen/README.md`).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fmt::Debug;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::num::NonZeroU32;
use std::ops::Range;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;
use uuid::Uuid;

/// Receives every reference value together with the name of its fixture.
pub trait CaseVisitor {
    /// Called once per case; `name` is the fixture file name without `.bin`.
    fn case<T>(&mut self, name: &'static str, value: &T)
    where
        T: Serialize + DeserializeOwned + PartialEq + Debug;
}

/// An `f32` compared by bit pattern, so that NaN and the sign of zero count.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct F32Bits(pub f32);

impl PartialEq for F32Bits {
    fn eq(&self, other: &Self) -> bool {
        self.0.to_bits() == other.0.to_bits()
    }
}

/// An `f64` compared by bit pattern, so that NaN and the sign of zero count.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct F64Bits(pub f64);

impl PartialEq for F64Bits {
    fn eq(&self, other: &Self) -> bool {
        self.0.to_bits() == other.0.to_bits()
    }
}

/// A unit struct: encoded as nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Marker;

/// A newtype struct: encoded as its content.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Meters(pub u32);

/// A tuple struct: fields back to back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rgb(pub u8, pub u8, pub u8);

/// A struct nested inside [`Outer`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Inner {
    /// A flag.
    pub flag: bool,
    /// A float.
    pub ratio: f64,
    /// A sequence of strings.
    pub tags: Vec<String>,
}

/// A struct with nested structs, options and a tuple.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Outer {
    /// An integer.
    pub id: u64,
    /// A string.
    pub name: String,
    /// A nested struct.
    pub inner: Inner,
    /// An optional nested struct.
    pub maybe: Option<Inner>,
    /// A tuple field.
    pub triple: (u8, i16, char),
    /// A newtype field.
    pub distance: Meters,
    /// A unit-struct field.
    pub marker: Marker,
}

/// An enum with all four kinds of variants.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    /// Unit variant, index 0.
    Empty,
    /// Unit variant, index 1.
    Point,
    /// Newtype variant, index 2.
    Circle(u32),
    /// Tuple variant, index 3.
    Segment(i8, String),
    /// Struct variant, index 4.
    Rect {
        /// Width.
        width: u16,
        /// Optional flag.
        filled: Option<bool>,
    },
}

/// A record resembling a persisted state file, mixing most of the data model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KitchenSink {
    /// Format version.
    pub version: u16,
    /// An identifier.
    pub id: Uuid,
    /// A string-keyed map.
    pub labels: BTreeMap<String, String>,
    /// Shapes of every kind.
    pub shapes: Vec<Shape>,
    /// A nested optional sequence.
    pub history: Option<Vec<Option<Outer>>>,
    /// Raw bytes.
    pub payload: ByteBuf,
    /// A network address.
    pub peer: IpAddr,
    /// A time span.
    pub timeout: Duration,
    /// A path.
    pub path: PathBuf,
    /// A wide integer.
    pub counter: i128,
}

fn inner() -> Inner {
    Inner {
        flag: true,
        ratio: -2.5,
        tags: vec!["alpha".to_owned(), String::new(), "γάμμα".to_owned()],
    }
}

fn outer() -> Outer {
    Outer {
        id: 0x0102_0304_0506_0708,
        name: "outer".to_owned(),
        inner: inner(),
        maybe: Some(Inner {
            flag: false,
            ratio: 0.0,
            tags: Vec::new(),
        }),
        triple: (255, -2, 'ж'),
        distance: Meters(1_000),
        marker: Marker,
    }
}

fn shapes() -> Vec<Shape> {
    vec![
        Shape::Empty,
        Shape::Point,
        Shape::Circle(7),
        Shape::Segment(-1, "seg".to_owned()),
        Shape::Rect {
            width: 640,
            filled: Some(true),
        },
    ]
}

/// Feeds every reference value to `visitor`.
pub fn for_each_case<V: CaseVisitor>(visitor: &mut V) {
    // bool
    visitor.case("bool_false", &false);
    visitor.case("bool_true", &true);

    // Integers: boundary values of every width.
    visitor.case("u8_bounds", &(u8::MIN, 1u8, 0x7Fu8, u8::MAX));
    visitor.case("u16_bounds", &(u16::MIN, 1u16, 0x1234u16, u16::MAX));
    visitor.case("u32_bounds", &(u32::MIN, 1u32, 0x1234_5678u32, u32::MAX));
    visitor.case(
        "u64_bounds",
        &(u64::MIN, 1u64, 0x0123_4567_89AB_CDEFu64, u64::MAX),
    );
    visitor.case(
        "u128_bounds",
        &(
            u128::MIN,
            1u128,
            0x0123_4567_89AB_CDEF_FEDC_BA98_7654_3210u128,
            u128::MAX,
        ),
    );
    visitor.case("i8_bounds", &(i8::MIN, -1i8, 0i8, 1i8, i8::MAX));
    visitor.case("i16_bounds", &(i16::MIN, -1i16, 0i16, 1i16, i16::MAX));
    visitor.case("i32_bounds", &(i32::MIN, -1i32, 0i32, 1i32, i32::MAX));
    visitor.case("i64_bounds", &(i64::MIN, -1i64, 0i64, 1i64, i64::MAX));
    visitor.case("i128_bounds", &(i128::MIN, -1i128, 0i128, 1i128, i128::MAX));
    visitor.case("usize_isize", &(0usize, 65_535usize, -1isize, 32_767isize));
    visitor.case("nonzero_u32", &NonZeroU32::MAX);

    // Floats, compared bit for bit.
    visitor.case(
        "f32_values",
        &(
            F32Bits(0.0),
            F32Bits(-0.0),
            F32Bits(1.5),
            F32Bits(f32::MIN),
            F32Bits(f32::MAX),
            F32Bits(f32::MIN_POSITIVE),
            F32Bits(f32::EPSILON),
            F32Bits(f32::INFINITY),
            F32Bits(f32::NEG_INFINITY),
            F32Bits(f32::NAN),
        ),
    );
    visitor.case(
        "f64_values",
        &(
            F64Bits(0.0),
            F64Bits(-0.0),
            F64Bits(1.5),
            F64Bits(f64::MIN),
            F64Bits(f64::MAX),
            F64Bits(f64::MIN_POSITIVE),
            F64Bits(f64::EPSILON),
            F64Bits(f64::INFINITY),
            F64Bits(f64::NEG_INFINITY),
            F64Bits(f64::NAN),
        ),
    );

    // char: every UTF-8 width and the boundaries between them.
    visitor.case("char_ascii", &'a');
    visitor.case("char_2_bytes", &'é');
    visitor.case("char_3_bytes", &'€');
    visitor.case("char_4_bytes", &'😀');
    visitor.case(
        "char_boundaries",
        &(
            '\0',
            '\u{7F}',
            '\u{80}',
            '\u{7FF}',
            '\u{800}',
            '\u{D7FF}',
            '\u{E000}',
            '\u{FFFF}',
            '\u{10000}',
            '\u{10FFFF}',
        ),
    );

    // Strings
    visitor.case("string_empty", &String::new());
    visitor.case("string_ascii", &"hello, world".to_owned());
    visitor.case("string_non_ascii", &"Привет, мир! 你好 🌍".to_owned());
    visitor.case("string_300_bytes", &"x".repeat(300));

    // Option
    visitor.case("option_none", &None::<u32>);
    visitor.case("option_some", &Some(0xDEAD_BEEFu32));
    visitor.case("option_nested_some_none", &Some(None::<u8>));
    visitor.case("option_nested_some_some", &Some(Some(9u8)));
    visitor.case("option_vec_none", &None::<Vec<Option<String>>>);
    visitor.case(
        "option_vec_some",
        &Some(vec![Some("a".to_owned()), None, Some(String::new())]),
    );
    visitor.case("option_vec_some_empty", &Some(Vec::<Option<String>>::new()));

    // Unit, unit struct, newtype struct, tuple struct, struct
    visitor.case("unit", &());
    visitor.case("unit_struct", &Marker);
    visitor.case("newtype_struct", &Meters(42));
    visitor.case("tuple_struct", &Rgb(1, 2, 3));
    visitor.case("struct_inner", &inner());
    visitor.case("struct_nested", &outer());
    visitor.case(
        "struct_nested_none",
        &Outer {
            maybe: None,
            ..outer()
        },
    );

    // Enum: all four variant kinds, indices 0 to 4.
    visitor.case("enum_unit_index_0", &Shape::Empty);
    visitor.case("enum_unit_index_1", &Shape::Point);
    visitor.case("enum_newtype", &Shape::Circle(0x0A0B_0C0D));
    visitor.case("enum_tuple", &Shape::Segment(-128, "tuple".to_owned()));
    visitor.case(
        "enum_struct",
        &Shape::Rect {
            width: 1920,
            filled: None,
        },
    );
    visitor.case("enum_all_variants", &shapes());
    visitor.case("result_ok", &Ok::<u8, String>(200));
    visitor.case("result_err", &Err::<u8, String>("failed".to_owned()));

    // Tuples and arrays (an array is encoded as a tuple: no length).
    visitor.case("tuple_1", &(77u8,));
    visitor.case(
        "tuple_mixed",
        &(1u8, "two".to_owned(), true, (-3i32, 4.0f64)),
    );
    visitor.case("array_u16", &[1u16, 2, 3, 0xFFFF]);
    visitor.case("array_empty", &[0u8; 0]);

    // Sequences
    visitor.case("vec_empty", &Vec::<u32>::new());
    visitor.case("vec_u32", &vec![1u32, 2, 3, u32::MAX]);
    visitor.case("vec_u8", &vec![0u8, 1, 2, 254, 255]);
    visitor.case(
        "vec_string",
        &vec!["one".to_owned(), String::new(), "три".to_owned()],
    );
    visitor.case("vec_nested", &vec![vec![1u8, 2], Vec::new(), vec![3]]);
    visitor.case("vec_unit", &vec![(), (), ()]);
    visitor.case("vec_struct", &vec![inner(), inner()]);
    visitor.case("vec_tuple", &vec![(1u8, 'a'), (2, 'б')]);
    visitor.case("vec_deque", &VecDeque::from([10i16, -20, 30]));
    visitor.case("boxed_slice", &vec![5u64, 6].into_boxed_slice());

    // Maps and sets. A `HashMap` with more than one entry has no stable
    // order, so multi-entry maps are `BTreeMap`s.
    visitor.case("hashmap_empty", &HashMap::<String, u32>::new());
    visitor.case(
        "hashmap_single",
        &HashMap::from([("key".to_owned(), 0x0102_0304u32)]),
    );
    visitor.case("hashset_single", &HashSet::from([-5i64]));
    visitor.case("btreemap_empty", &BTreeMap::<u8, u8>::new());
    visitor.case(
        "btreemap_string_u32",
        &BTreeMap::from([
            ("a".to_owned(), 1u32),
            ("b".to_owned(), 2),
            ("ключ".to_owned(), 3),
        ]),
    );
    visitor.case(
        "btreemap_nested",
        &BTreeMap::from([
            (1u8, vec!["x".to_owned()]),
            (2, Vec::new()),
            (3, vec!["y".to_owned(), "z".to_owned()]),
        ]),
    );
    visitor.case("btreeset", &BTreeSet::from(['a', 'b', 'я']));

    // Bytes through `serialize_bytes`.
    visitor.case("bytes_empty", &ByteBuf::new());
    visitor.case("bytes", &ByteBuf::from(vec![0u8, 1, 2, 0x7F, 0x80, 0xFF]));
    visitor.case("bytes_option", &Some(ByteBuf::from(vec![0xAAu8; 17])));

    // Third-party and std types whose encoding depends on
    // `is_human_readable() == false`.
    visitor.case("uuid_nil", &Uuid::nil());
    visitor.case(
        "uuid",
        &Uuid::from_u128(0x0011_2233_4455_6677_8899_AABB_CCDD_EEFF),
    );
    visitor.case("ipaddr_v4", &IpAddr::V4(Ipv4Addr::new(192, 168, 1, 254)));
    visitor.case(
        "ipaddr_v6",
        &IpAddr::V6(Ipv6Addr::new(0x2001, 0xDB8, 0, 0, 0, 0xFF00, 0x42, 0x8329)),
    );
    visitor.case("ipv4addr", &Ipv4Addr::LOCALHOST);
    visitor.case("ipv6addr", &Ipv6Addr::LOCALHOST);
    visitor.case(
        "socketaddr_v4",
        &SocketAddr::from((Ipv4Addr::new(10, 0, 0, 1), 8080)),
    );
    visitor.case(
        "socketaddr_v6",
        &SocketAddr::from((Ipv6Addr::LOCALHOST, 443)),
    );
    visitor.case("duration_zero", &Duration::ZERO);
    visitor.case("duration", &Duration::new(86_400, 123_456_789));
    visitor.case("duration_max", &Duration::MAX);
    visitor.case("system_time_epoch", &SystemTime::UNIX_EPOCH);
    visitor.case("pathbuf", &PathBuf::from("/var/lib/app/state.bin"));
    visitor.case("pathbuf_non_ascii", &PathBuf::from("данные/файл.bin"));
    visitor.case("pathbuf_empty", &PathBuf::new());
    visitor.case(
        "range_u32",
        &Range {
            start: 10u32,
            end: 20u32,
        },
    );

    // A composite resembling a real persisted record.
    visitor.case(
        "kitchen_sink",
        &KitchenSink {
            version: 3,
            id: Uuid::from_u128(0xFFEE_DDCC_BBAA_9988_7766_5544_3322_1100),
            labels: BTreeMap::from([
                ("env".to_owned(), "prod".to_owned()),
                ("zone".to_owned(), "eu-1".to_owned()),
            ]),
            shapes: shapes(),
            history: Some(vec![Some(outer()), None]),
            payload: ByteBuf::from(vec![9u8, 8, 7]),
            peer: IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)),
            timeout: Duration::new(30, 500_000_000),
            path: PathBuf::from("relative/dir"),
            counter: -170_141_183_460_469_231_731_687_303_715_884_105_728,
        },
    );
}
