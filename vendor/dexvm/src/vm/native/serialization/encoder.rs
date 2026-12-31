//! Writing to a format of the extension's own: `AbstractEncoder`, its base class, and the built-in serializers when their encoder
//! is not the host's JSON one.

use super::*;

const DESCRIPTOR: &str = "Lkotlinx/serialization/descriptors/SerialDescriptor;";

fn nothing(_vm: &mut Vm, _args: &[JValue]) -> R {
    Ok(JValue::Null)
}

fn yes(_vm: &mut Vm, _args: &[JValue]) -> R {
    Ok(JValue::Int(1))
}

fn itself(_vm: &mut Vm, args: &[JValue]) -> R {
    Ok(args[0])
}

fn begin_collection(vm: &mut Vm, args: &[JValue]) -> R {
    let sig = format!("({DESCRIPTOR})Lkotlinx/serialization/encoding/CompositeEncoder;");
    inv_virt(vm, args[0], "beginStructure", &sig, &[args[1]])
}

fn no_value(vm: &mut Vm, args: &[JValue]) -> R {
    let class = obj_class(vm, args[0].as_obj());
    let class = vm.class_desc_str(class);
    Err(serialization_err(vm, format!("'{class}' can't write such a value")))
}

/// `encodeInt(5)` and its like: `encodeValue`, with the value as an object.
fn value_of(vm: &mut Vm, args: &[JValue], class: &str) -> R {
    let class = vm.intern(class);
    let value = vm.boxed_for(class, args[1]);
    inv_virt(vm, args[0], "encodeValue", "(Ljava/lang/Object;)V", &[value])
}

fn encode_enum(vm: &mut Vm, args: &[JValue]) -> R {
    value_of(vm, &[args[0], args[2]], "Ljava/lang/Integer;")
}

/// What is written of an element: nothing when `encodeElement` says no.
fn wants_element(vm: &mut Vm, args: &[JValue]) -> Result<bool, NatErr> {
    let wanted = inv_virt(vm, args[0], "encodeElement", &format!("({DESCRIPTOR}I)Z"), &[args[1], args[2]])?;
    Ok(bool_of(vm, wanted))
}

macro_rules! simple {
    ($($value:ident, $element:ident, $name:literal, $type:literal, $class:literal;)*) => {
        $(
            fn $value(vm: &mut Vm, args: &[JValue]) -> R {
                value_of(vm, args, $class)
            }
            fn $element(vm: &mut Vm, args: &[JValue]) -> R {
                if wants_element(vm, args)? {
                    inv_virt(vm, args[0], $name, concat!("(", $type, ")V"), &[args[3]])?;
                }
                Ok(JValue::Null)
            }
        )*
        const SIMPLE: &[NativeEntry] = &[
            $(
                ne!(ABSTRACT, $name, concat!("(", $type, ")V"), true, $value),
                ne!(ABSTRACT, concat!($name, "Element"), concat!("(Lkotlinx/serialization/descriptors/SerialDescriptor;I", $type, ")V"), true, $element),
            )*
        ];
    };
}

const ABSTRACT: &str = "Lkotlinx/serialization/encoding/AbstractEncoder;";
const JSON: &str = "Lkotlinx/serialization/json/internal/StreamingJsonEncoder;";
const WITH: &str = "(Lkotlinx/serialization/SerializationStrategy;Ljava/lang/Object;)V";

simple! {
    boolean, boolean_element, "encodeBoolean", "Z", "Ljava/lang/Boolean;";
    byte, byte_element, "encodeByte", "B", "Ljava/lang/Byte;";
    short, short_element, "encodeShort", "S", "Ljava/lang/Short;";
    int, int_element, "encodeInt", "I", "Ljava/lang/Integer;";
    long, long_element, "encodeLong", "J", "Ljava/lang/Long;";
    float, float_element, "encodeFloat", "F", "Ljava/lang/Float;";
    double, double_element, "encodeDouble", "D", "Ljava/lang/Double;";
    character, character_element, "encodeChar", "C", "Ljava/lang/Character;";
    string, string_element, "encodeString", "Ljava/lang/String;", "Ljava/lang/String;";
}

fn serializable(vm: &mut Vm, args: &[JValue]) -> R {
    write(vm, args[1], args[0], args[2])
}

fn nullable_serializable(vm: &mut Vm, args: &[JValue]) -> R {
    if args[2].is_null_ref() {
        return inv_virt(vm, args[0], "encodeNull", "()V", &[]);
    }
    inv_virt(vm, args[0], "encodeNotNullMark", "()V", &[])?;
    inv_virt(vm, args[0], "encodeSerializableValue", WITH, &[args[1], args[2]])
}

fn serializable_element(vm: &mut Vm, args: &[JValue]) -> R {
    if wants_element(vm, args)? {
        inv_virt(vm, args[0], "encodeSerializableValue", WITH, &[args[3], args[4]])?;
    }
    Ok(JValue::Null)
}

fn nullable_serializable_element(vm: &mut Vm, args: &[JValue]) -> R {
    if wants_element(vm, args)? {
        inv_virt(vm, args[0], "encodeNullableSerializableValue", WITH, &[args[3], args[4]])?;
    }
    Ok(JValue::Null)
}

fn inline_element(vm: &mut Vm, args: &[JValue]) -> R {
    wants_element(vm, args)?;
    let element = inv_virt(vm, args[1], "getElementDescriptor", &format!("(I){DESCRIPTOR}"), &[args[2]])?;
    let sig = format!("({DESCRIPTOR})Lkotlinx/serialization/encoding/Encoder;");
    inv_virt(vm, args[0], "encodeInline", &sig, &[element])
}

/// `serializer.serialize(encoder, value)`, for the host's serializers and the extension's.
fn write(vm: &mut Vm, serializer: JValue, encoder: JValue, value: JValue) -> R {
    if matches!(payload(vm, encoder), Some(Native::JsonEncoder { .. } | Native::JsonEncoderWithConfig { .. })) {
        let config = encoder_config(vm, encoder);
        let encoded = run_serializer_encode(vm, serializer, value, config)?;
        return encoder_set_value(vm, encoder, encoded);
    }
    let parts = match payload(vm, serializer) {
        Some(Native::PrimitiveSerializer(kind)) => {
            let kind = *kind;
            return write_primitive(vm, serializer, kind, encoder, value);
        }
        Some(Native::EnumSerializer { values, .. }) => {
            let Some(index) = values.iter().position(|v| *v == value) else {
                return Err(serialization_err(vm, "not a value of this enum"));
            };
            let descriptor = serializer_get_descriptor(vm, serializer)?;
            let index = JValue::Int(index as i32);
            return inv_virt(vm, encoder, "encodeEnum", &format!("({DESCRIPTOR}I)V"), &[descriptor, index]);
        }
        Some(Native::ArrayListSerializer { child } | Native::ReferenceArraySerializer { child, .. }) => {
            let child = *child;
            let items = match payload(vm, value) {
                Some(Native::Array(ArrayData::Obj(items))) => items.clone(),
                _ => coll_elems(vm, value)?,
            };
            items.into_iter().map(|item| (child, item)).collect::<Vec<_>>()
        }
        Some(Native::LinkedHashMapSerializer { key, value: of_value }) => {
            let (key, of_value) = (*key, *of_value);
            let Some(Native::Map(entries)) = payload(vm, value) else {
                return Err(serialization_err(vm, "not a map that can be written"));
            };
            entries.iter().flat_map(|(k, v)| [(key, *k), (of_value, *v)]).collect()
        }
        Some(Native::TupleSerializer(children)) => {
            let children = children.clone();
            let values = match payload(vm, value) {
                Some(Native::Pair(a, b)) => vec![*a, *b],
                Some(Native::Triple(a, b, c)) => vec![*a, *b, *c],
                _ => return Err(npe(vm)),
            };
            children.into_iter().zip(values).collect()
        }
        _ => {
            invoke_serialize(vm, serializer, encoder, value)?;
            return Ok(JValue::Null);
        }
    };
    let (name, sig, size) = match payload(vm, serializer) {
        Some(Native::TupleSerializer(_)) => ("beginStructure", "", None),
        Some(Native::LinkedHashMapSerializer { .. }) => ("beginCollection", "I", Some(parts.len() / 2)),
        _ => ("beginCollection", "I", Some(parts.len())),
    };
    let descriptor = serializer_get_descriptor(vm, serializer)?;
    let mut args = vec![descriptor];
    args.extend(size.map(|size| JValue::Int(size as i32)));
    let sig = format!("({DESCRIPTOR}{sig})Lkotlinx/serialization/encoding/CompositeEncoder;");
    let composite = inv_virt(vm, encoder, name, &sig, &args)?;
    let sig = format!("({DESCRIPTOR}ILkotlinx/serialization/SerializationStrategy;Ljava/lang/Object;)V");
    for (index, (serializer, part)) in parts.into_iter().enumerate() {
        let args = [descriptor, JValue::Int(index as i32), serializer, part];
        inv_virt(vm, composite, "encodeSerializableElement", &sig, &args)?;
    }
    inv_virt(vm, composite, "endStructure", &format!("({DESCRIPTOR})V"), &[descriptor])
}

fn write_primitive(vm: &mut Vm, serializer: JValue, kind: PrimitiveSerializerKind, encoder: JValue, value: JValue) -> R {
    let class = obj_class(vm, serializer.as_obj());
    let is_bool = vm.class_desc_str(class).contains("BooleanSerializer");
    let (name, sig, value) = match kind {
        PrimitiveSerializerKind::String => ("encodeString", "(Ljava/lang/String;)V", value),
        PrimitiveSerializerKind::Instant => {
            let text = to_string_of(vm, value)?;
            ("encodeString", "(Ljava/lang/String;)V", new_str(vm, &text))
        }
        PrimitiveSerializerKind::Int if is_bool => ("encodeBoolean", "(Z)V", JValue::Int(i32::from(bool_of(vm, value)))),
        PrimitiveSerializerKind::Int => ("encodeInt", "(I)V", JValue::Int(int_of(vm, value))),
        PrimitiveSerializerKind::Long => ("encodeLong", "(J)V", JValue::Long(long_of(vm, value))),
        PrimitiveSerializerKind::Float => ("encodeFloat", "(F)V", JValue::Float(float_of(vm, value))),
        PrimitiveSerializerKind::Double => ("encodeDouble", "(D)V", JValue::Double(double_of(vm, value))),
    };
    inv_virt(vm, encoder, name, sig, &[value])
}

fn serialize(vm: &mut Vm, args: &[JValue]) -> R {
    write(vm, args[0], args[1], args[2])
}

fn json_null(vm: &mut Vm, args: &[JValue]) -> R {
    encoder_set_value(vm, args[0], JsonVal::Null)
}

macro_rules! serializers {
    ($($class:literal),*) => {
        const SERIALIZERS: &[NativeEntry] = &[$(
            ne!(concat!("Lkotlinx/serialization/internal/", $class, "Serializer;"), "serialize", "(Lkotlinx/serialization/encoding/Encoder;Ljava/lang/Object;)V", true, serialize),
        )*];
    };
}
serializers!("String", "Boolean", "Int", "Long", "Float", "Double", "ArrayList", "ReferenceArray", "LinkedHashMap", "Pair", "Triple", "Enum");

const REST: &[NativeEntry] = &[
    ne!(ABSTRACT, "<init>", "()V", true, nothing),
    ne!(ABSTRACT, "beginStructure", "(Lkotlinx/serialization/descriptors/SerialDescriptor;)Lkotlinx/serialization/encoding/CompositeEncoder;", true, itself),
    ne!(ABSTRACT, "beginCollection", "(Lkotlinx/serialization/descriptors/SerialDescriptor;I)Lkotlinx/serialization/encoding/CompositeEncoder;", true, begin_collection),
    ne!(ABSTRACT, "endStructure", "(Lkotlinx/serialization/descriptors/SerialDescriptor;)V", true, nothing),
    ne!(ABSTRACT, "encodeElement", "(Lkotlinx/serialization/descriptors/SerialDescriptor;I)Z", true, yes),
    ne!(ABSTRACT, "shouldEncodeElementDefault", "(Lkotlinx/serialization/descriptors/SerialDescriptor;I)Z", true, yes),
    ne!(ABSTRACT, "encodeValue", "(Ljava/lang/Object;)V", true, no_value),
    ne!(ABSTRACT, "encodeNull", "()V", true, no_value),
    ne!(ABSTRACT, "encodeNotNullMark", "()V", true, nothing),
    ne!(ABSTRACT, "encodeEnum", "(Lkotlinx/serialization/descriptors/SerialDescriptor;I)V", true, encode_enum),
    ne!(ABSTRACT, "encodeInline", "(Lkotlinx/serialization/descriptors/SerialDescriptor;)Lkotlinx/serialization/encoding/Encoder;", true, itself),
    ne!(ABSTRACT, "encodeInlineElement", "(Lkotlinx/serialization/descriptors/SerialDescriptor;I)Lkotlinx/serialization/encoding/Encoder;", true, inline_element),
    ne!(ABSTRACT, "encodeSerializableValue", WITH, true, serializable),
    ne!(ABSTRACT, "encodeNullableSerializableValue", WITH, true, nullable_serializable),
    ne!(ABSTRACT, "encodeSerializableElement", "(Lkotlinx/serialization/descriptors/SerialDescriptor;ILkotlinx/serialization/SerializationStrategy;Ljava/lang/Object;)V", true, serializable_element),
    ne!(ABSTRACT, "encodeNullableSerializableElement", "(Lkotlinx/serialization/descriptors/SerialDescriptor;ILkotlinx/serialization/SerializationStrategy;Ljava/lang/Object;)V", true, nullable_serializable_element),
    // A serializer of the extension's own may hand its value on to another one.
    ne!(JSON, "encodeSerializableValue", WITH, true, serializable),
    ne!(JSON, "encodeNullableSerializableValue", WITH, true, nullable_serializable),
    ne!(JSON, "encodeNull", "()V", true, json_null),
    ne!(JSON, "encodeNotNullMark", "()V", true, nothing),
];

pub(crate) const TABLES: &[&[NativeEntry]] = &[SIMPLE, SERIALIZERS, REST];

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    thread_local!(static WRITTEN: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) });

    fn note(text: &str) {
        WRITTEN.with_borrow_mut(|w| {
            w.push_str(text);
            w.push(' ');
        });
    }

    // What an extension's format would override; in the table of tests only.
    fn value(vm: &mut Vm, args: &[JValue]) -> R {
        let text = to_string_of(vm, args[1])?;
        note(&text);
        Ok(JValue::Null)
    }
    fn null(_vm: &mut Vm, _args: &[JValue]) -> R {
        note("null");
        Ok(JValue::Null)
    }
    fn begin(vm: &mut Vm, args: &[JValue]) -> R {
        note(&format!("[{}", int_of(vm, args[2])));
        Ok(args[0])
    }
    fn end(_vm: &mut Vm, _args: &[JValue]) -> R {
        note("]");
        Ok(JValue::Null)
    }

    const FORMAT: &str = "Lkotlinx/serialization/encoding/TestEncoder;";
    pub(crate) const TABLE: &[NativeEntry] = &[
        ne!(FORMAT, "encodeValue", "(Ljava/lang/Object;)V", true, value),
        ne!(FORMAT, "encodeNull", "()V", true, null),
        ne!(FORMAT, "beginCollection", "(Lkotlinx/serialization/descriptors/SerialDescriptor;I)Lkotlinx/serialization/encoding/CompositeEncoder;", true, begin),
        ne!(FORMAT, "endStructure", "(Lkotlinx/serialization/descriptors/SerialDescriptor;)V", true, end),
    ];

    #[test]
    fn an_extension_writes_its_own_format() {
        let mut vm = Vm::new(Vec::new(), Box::new(Vec::new())).unwrap();
        let vm = &mut vm;
        let kinds = [("String", PrimitiveSerializerKind::String), ("Int", PrimitiveSerializerKind::Int), ("Boolean", PrimitiveSerializerKind::Int)];
        let [string, int, boolean] =
            kinds.map(|(name, kind)| alloc(vm, &format!("Lkotlinx/serialization/internal/{name}Serializer;"), Native::PrimitiveSerializer(kind)).unwrap());
        let nullable = builtin_get_nullable(vm, &[int]).unwrap();
        let list = "Lkotlinx/serialization/internal/ArrayListSerializer;";
        let list = alloc(vm, list, Native::ArrayListSerializer { child: nullable }).unwrap();
        let map = "Lkotlinx/serialization/internal/LinkedHashMapSerializer;";
        let map = alloc(vm, map, Native::LinkedHashMapSerializer { key: string, value: list }).unwrap();

        let four = alloc(vm, "Ljava/lang/Integer;", Native::IntBox(4)).unwrap();
        let yes = alloc(vm, "Ljava/lang/Boolean;", Native::BoolBox(true)).unwrap();
        let items = alloc(vm, "Ljava/util/ArrayList;", Native::List(vec![four, JValue::Null])).unwrap();
        let key = new_str(vm, "key");
        let entries = alloc(vm, "Ljava/util/HashMap;", Native::Map(vec![(key, items)])).unwrap();
        for (class, expected) in [(FORMAT, "[1 key [2 4 null ] ] true "), (JSON, "")] {
            WRITTEN.take();
            let encoder = if class == JSON {
                alloc(vm, class, Native::JsonEncoder { value: None, elements: Vec::new() }).unwrap()
            } else {
                alloc(vm, class, Native::Opaque).unwrap()
            };
            inv_virt(vm, encoder, "encodeSerializableValue", WITH, &[map, entries]).unwrap();
            if class == JSON {
                let Some(Native::JsonEncoder { value: Some(value), .. }) = payload(vm, encoder) else { panic!("no value") };
                let inside = JsonVal::Array(vec![JsonVal::Int(4), JsonVal::Null].into());
                assert_eq!(*value, JsonVal::Object(vec![("key".into(), inside)].into()));
            } else {
                inv_virt(vm, boolean, "serialize", "(Lkotlinx/serialization/encoding/Encoder;Ljava/lang/Object;)V", &[encoder, yes]).unwrap();
            }
            assert_eq!(WRITTEN.take(), expected);
        }

        let pair = alloc(vm, "Lkotlinx/serialization/internal/PairSerializer;", Native::TupleSerializer(vec![string, boolean])).unwrap();
        let two = alloc(vm, "Lkotlin/Pair;", Native::Pair(key, yes)).unwrap();
        let encoder = alloc(vm, FORMAT, Native::Opaque).unwrap();
        inv_virt(vm, encoder, "encodeSerializableValue", WITH, &[pair, two]).unwrap();
        assert_eq!(WRITTEN.take(), "key true ] ");
    }
}
