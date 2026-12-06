use godot::prelude::*;

#[derive(GodotClass)]
#[class(no_init, base = RefCounted)]
struct NativeSjis;

#[godot_api]
impl NativeSjis {
    #[func]
    fn code_point(bytes: PackedByteArray, at: i64) -> i64 {
        usize::try_from(at)
            .map(|offset| i64::from(sc2k_assets::text::sjis::decode_at(bytes.as_slice(), offset).0))
            .unwrap_or(0)
    }

    #[func]
    fn is_text(bytes: PackedByteArray, record_boundaries: PackedInt32Array) -> bool {
        let boundaries: Vec<usize> = record_boundaries
            .as_slice()
            .iter()
            .filter_map(|&offset| usize::try_from(offset).ok())
            .collect();

        sc2k_assets::text::sjis::is_text(bytes.as_slice(), &boundaries)
    }

    #[func]
    fn decode_text(bytes: PackedByteArray) -> GString {
        GString::from(&sc2k_assets::text::sjis::decode_text(bytes.as_slice()))
    }

    #[func]
    fn is_grammar(grammar: PackedByteArray, offsets: PackedByteArray) -> bool {
        sc2k_assets::text::sjis::is_grammar(grammar.as_slice(), offsets.as_slice())
    }

    #[func]
    fn encode_text(text: GString, max_bytes: i64) -> PackedByteArray {
        let limit = usize::try_from(max_bytes).unwrap_or(0);
        let bytes = sc2k_assets::text::sjis::encode_text(&text.to_string(), limit);
        PackedByteArray::from(bytes.as_slice())
    }

}
