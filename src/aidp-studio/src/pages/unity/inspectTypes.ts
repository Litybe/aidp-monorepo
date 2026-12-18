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
