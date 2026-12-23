// The incidents of the pipeline doctor, as `GET /api/flows/:key/doctor` serves them (camelCase;
// `diagnosis` keeps the snake_case keys of `diagnosis.json`).

import type { DoctorIncident } from '../generated/DoctorIncident'
export type { DoctorDiagnosis } from '../generated/DoctorDiagnosis'
export type { DoctorIncident } from '../generated/DoctorIncident'
export type { DoctorOutcome } from '../generated/DoctorOutcome'
export type { DoctorStatus } from '../generated/DoctorStatus'
export type { DoctorTrigger } from '../generated/DoctorTrigger'

/** `GET /api/flows/:key/doctor`. */
export interface FlowDoctor {
  key: string
  enabled: boolean
  incidents: DoctorIncident[]
}
