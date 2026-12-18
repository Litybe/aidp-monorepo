export type IssueSeverity = 'error' | 'warning' | 'info'
export type IssueKind = 'missing_script' | 'broken_guid' | 'pixel_art_import' | 'audio_import' | 'unused_asset'

export interface HealthIssue {
  kind: IssueKind
  severity: IssueSeverity
  path: string
  guid: string | null
  message: string
  size_bytes: number
}

export interface UnityHealthReport {
  project_root: string
  summary: { errors: number; warnings: number; infos: number; unused_total: number; unused_bytes: number }
  issues: HealthIssue[]
  total_assets: number
}

export interface UnityAssetDeps {
  asset_path: string
  guid: string
  references: string[]
  referenced_by: string[]
}

export interface SpriteInfo {
  path: string
  guid: string
  size_bytes: number
  texture_type: number | null
  ppu: number | null
  filter_mode: number | null
  compression: number | null
  normal_map_path: string | null
  normal_map_linked_in_meta: boolean
  normal_map_type_ok: boolean | null
  referenced_by_count: number
}

export interface AudioClip {
  path: string
  guid: string
  size_bytes: number
  extension: string
  load_type: number | null
  force_to_mono: boolean | null
  compression_format: number | null
  referenced_by: string[]
  warnings: string[]
}

export interface SliceRect {
  x: number
  y: number
  width: number
  height: number
}

export interface SpriteRef {
  guid: string
  file_id: string
  texture_path: string
  sprite_name: string | null
  rect: SliceRect | null
  pivot: [number, number]
  pixels_per_unit: number
}

export interface PrefabSummary {
  path: string
  guid: string
  root_name: string
  is_variant: boolean
  source_prefab_path: string | null
  game_object_count: number
  component_count: number
  missing_script_count: number
  size_bytes: number
}

export interface PrefabField {
  name: string
  kind: 'number' | 'bool' | 'string' | 'vector'
  value: number | boolean | string | { x?: number; y?: number; z?: number }
}

export interface PrefabComponent {
  file_id: string
  class_id: number
  type_name: string
  script_path: string | null
  missing_script: boolean
  fields: PrefabField[]
}

export interface PrefabNode {
  file_id: string
  transform_file_id: string | null
  parent_file_id: string | null
  children_ids: string[]
  name: string
  active: boolean
  tag: string
  layer: number
  local_position: [number, number, number]
  local_scale: [number, number, number]
  components: PrefabComponent[]
}

export interface PrefabOverride {
  prefab_instance_id: string
  target_file_id: string
  property_path: string
  value: string
  object_reference: string | null
}

export interface PrefabGizmo2D {
  node_file_id: string
  component_file_id: string
  kind: 'sprite' | 'box' | 'circle' | 'capsule'
  x: number
  y: number
  width: number
  height: number
  radius: number
  vertical: boolean
  is_trigger: boolean
  enabled: boolean
  scale: [number, number]
  sorting_order: number
  flip_x: boolean
  flip_y: boolean
  sprite: SpriteRef | null
}

export interface PrefabDetail {
  path: string
  guid: string
  root_name: string
  is_variant: boolean
  source_prefab_path: string | null
  missing_script_count: number
  nodes: PrefabNode[]
  overrides: PrefabOverride[]
  gizmos: PrefabGizmo2D[]
}

export interface PrefabFieldPatch {
  file_id: string
  property_path: string
  value: string
}

export interface PrefabPatchResult {
  path: string
  dry_run: boolean
  applied: number
  diff: string
}

export interface AnimSummary {
  path: string
  guid: string
  name: string
  sample_rate: number
  duration_sec: number
  frame_count: number
  loop_time: boolean
  event_count: number
  collider_curve_count: number
  size_bytes: number
}

export interface AnimFrame {
  time: number
  frame_index: number
  guid: string
  file_id: string
  texture_path: string | null
  sprite_name: string | null
  rect: SliceRect | null
  pivot: [number, number]
  pixels_per_unit: number
}

export interface AnimEvent {
  time: number
  function_name: string
  string_param: string
  int_param: number
  float_param: number
}

export interface AnimFloatCurve {
  path: string
  attribute: string
  class_id: number
  keys: [number, number][]
}

export interface AnimDetail {
  path: string
  guid: string
  name: string
  sample_rate: number
  duration_sec: number
  loop_time: boolean
  frames: AnimFrame[]
  events: AnimEvent[]
  collider_curves: AnimFloatCurve[]
}

export type AnimatorParamKind = 'float' | 'int' | 'bool' | 'trigger' | 'unknown'
export type AnimatorMode = 'if' | 'if_not' | 'greater' | 'less' | 'equals' | 'not_equals' | 'unknown'

export interface AnimatorSummary {
  path: string
  guid: string
  name: string
  layer_count: number
  param_count: number
  state_count: number
  transition_count: number
  orphan_state_count: number
  missing_motion_count: number
  size_bytes: number
}

export interface AnimatorParam {
  name: string
  kind: AnimatorParamKind
  default_float: number
  default_int: number
  default_bool: boolean
}

export interface AnimatorCondition {
  parameter: string
  mode: AnimatorMode
  threshold: number
}

export interface AnimatorTransition {
  file_id: string
  src_state: string | null
  dst_state: string | null
  is_exit: boolean
  has_exit_time: boolean
  exit_time: number
  duration: number
  conditions: AnimatorCondition[]
}

export interface AnimatorState {
  file_id: string
  name: string
  speed: number
  x: number
  y: number
  motion_path: string | null
  motion_guid: string | null
  is_default: boolean
  is_orphan: boolean
  missing_motion: boolean
  transitions: AnimatorTransition[]
}

export interface AnimatorLayer {
  name: string
  default_state: string | null
  states: AnimatorState[]
  any_state_transitions: AnimatorTransition[]
}

export interface AnimatorIssue {
  kind: 'orphan_state' | 'missing_motion' | 'unknown_param' | 'dead_end_state'
  layer: string
  state: string | null
  message: string
}

export interface AnimatorDetail {
  path: string
  guid: string
  name: string
  parameters: AnimatorParam[]
  layers: AnimatorLayer[]
  issues: AnimatorIssue[]
}

export interface ScriptableTypeSummary {
  script_guid: string
  script_name: string
  script_path: string | null
  count: number
  folders: string[]
  anomaly_count: number
}

export interface ScriptableColumn {
  name: string
  kind: 'string' | 'number' | 'bool' | 'ref' | 'list'
  editable: boolean
}

export interface ScriptableRow {
  path: string
  guid: string
  name: string
  file_id: string
  fields: Record<string, string>
  anomalies: string[]
}

export interface ScriptableTable {
  script_guid: string
  script_name: string
  script_path: string | null
  columns: ScriptableColumn[]
  rows: ScriptableRow[]
}

export interface SortingLayer {
  name: string
  unique_id: string
  locked: boolean
}

export interface SceneSummary {
  path: string
  guid: string
  size_bytes: number
  game_object_count: number
  sprite_renderer_count: number
  tilemap_count: number
  light2d_count: number
  missing_script_count: number
  sorting_layer_usage: Record<string, number>
}

export interface LdtkLevel {
  identifier: string
  uid: number
  world_x: number
  world_y: number
  px_wid: number
  px_hei: number
  bg_color: string | null
  neighbours: number[]
  entity_count: number
  light_entity_count: number
}

export interface LdtkMap {
  path: string
  size_bytes: number
  world_layout: string | null
  default_grid_size: number | null
  external_levels: boolean
  layer_defs: { identifier: string; type: string }[]
  entity_defs: { identifier: string }[]
  levels: LdtkLevel[]
  error: string | null
}

export interface ScenesReport {
  tag_manager: { tags: string[]; layers: string[]; sorting_layers: SortingLayer[]; rendering_layers: string[] }
  scenes: SceneSummary[]
  ldtk_maps: LdtkMap[]
}

export interface PaletteSource {
  path: string
  name: string
  color_count: number
}

export interface PaletteColor {
  hex: string
  pixel_count: number
  sprite_count: number
}

export interface SpritePalette {
  path: string
  guid: string
  width: number
  height: number
  unique_colors: number
  opaque_pixels: number
  partial_alpha_pixels: number
  off_palette_pixels: number
  off_palette_samples: string[]
}

export interface PaletteReport {
  palette_sources: PaletteSource[]
  mode: 'custom' | 'file' | 'extracted'
  active_palette: string[]
  dominant_colors: PaletteColor[]
  summary: {
    sprites_scanned: number
    sprites_skipped: number
    sprites_with_partial_alpha: number
    total_partial_alpha_pixels: number
    sprites_with_off_palette: number
    total_off_palette_pixels: number
    total_unique_colors: number
  }
  sprites: SpritePalette[]
}

export interface BuildSceneEntry {
  path: string
  enabled: boolean
  guid: string
}

export interface CategoryWeight {
  category: string
  count: number
  bytes: number
  share_pct: number
}

export interface FolderWeight {
  path: string
  count: number
  bytes: number
  share_pct: number
}

export interface HeavyAsset {
  path: string
  guid: string
  category: string
  size_bytes: number
  is_unused: boolean
}

export interface BuildReport {
  unity_version: string | null
  build_scenes: BuildSceneEntry[]
  has_build_report: boolean
  build_report_size_bytes: number | null
  last_build: { build_target: string | null; total_size_bytes: number | null; total_time_sec: number | null } | null
  total_assets: number
  total_bytes: number
  unused_assets: number
  unused_bytes: number
  categories: CategoryWeight[]
  top_folders: FolderWeight[]
  top_assets: HeavyAsset[]
}

export interface ProfilerSnapshot {
  timestamp: string
  label: string
  frame_time_ms: number
  gc_alloc_kb: number
  fps: number | null
  memory_mb: number | null
  draw_calls: number | null
}

export interface BuildResponse {
  report: BuildReport
  profiler_snapshots: ProfilerSnapshot[]
}
