class_name DataUsaResource
extends RefCounted
## The newspaper grammar of DATA_USA.DAT and its index. The native simulation
## library reads it; see native/core/assets/src/data_usa.rs.

const TABLE_ENTRY_COUNT := 250
const PHRASE_COUNT := 2500

var bases := PackedInt32Array()
var counts := PackedInt32Array()
var offsets := PackedInt32Array()
var grammar := PackedByteArray()
var is_johab := false
var is_sjis := false
var load_error := ""


static func load_path(data_path: String, index_path: String) -> DataUsaResource:
	var result := DataUsaResource.new()
	result._load(data_path, index_path)

	return result


func is_valid() -> bool:
	return load_error.is_empty()


func _load(data_path: String, index_path: String) -> void:
	var actual_data_path := data_path
	var actual_index_path := index_path

	# 日本語ロケール設定時、同じフォルダに DATA_JPN.DAT / DATA_JPN.IDX があれば優先して読み込む
	if TranslationServer.get_locale().begins_with("ja"):
		var dir := data_path.get_base_dir()
		var jpn_data := dir.path_join("DATA_JPN.DAT")
		var jpn_index := dir.path_join("DATA_JPN.IDX")
		if FileAccess.file_exists(jpn_data) and FileAccess.file_exists(jpn_index):
			actual_data_path = jpn_data
			actual_index_path = jpn_index

	var data := FileAccess.get_file_as_bytes(actual_data_path)

	if data.is_empty():
		load_error = "cannot read DATA_USA data file: %s" % actual_data_path

		return

	var index := FileAccess.get_file_as_bytes(actual_index_path)

	if index.is_empty():
		load_error = "cannot read DATA_USA index file: %s" % actual_index_path

		return

	var parsed := NativeNewspaper.parse_data_usa(data, index)

	if not parsed.ok:
		load_error = parsed.error

		return
		
	bases = parsed.bases
	counts = parsed.counts
	offsets = parsed.offsets
	grammar = parsed.grammar
	is_johab = parsed.is_johab
	is_sjis = parsed.is_sjis
