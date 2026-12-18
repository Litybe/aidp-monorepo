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
