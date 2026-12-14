import { useSyncExternalStore } from 'react'

/** Below Tailwind's `md`: phone layout (bottom tab bar, compact top bar). */
export const MOBILE_QUERY = '(max-width: 767.98px)'
/** Tablet layout (768px..1023px): sidebar collapsed to icon rail. */
export const TABLET_QUERY = '(min-width: 768px) and (max-width: 1023.98px)'
/** Wide desktop layout (>= 1280px): session side panel sits inline. */
export const WIDE_PANEL_QUERY = '(min-width: 1280px)'

function subscribeQuery(query: string) {
  return (listener: () => void): (() => void) => {
    if (typeof window.matchMedia !== 'function') return () => {}
    const list = window.matchMedia(query)
    list.addEventListener('change', listener)
    return () => list.removeEventListener('change', listener)
  }
}

const subscribeMobile = subscribeQuery(MOBILE_QUERY)
const subscribeTablet = subscribeQuery(TABLET_QUERY)
const subscribeWidePanel = subscribeQuery(WIDE_PANEL_QUERY)
const snapshotMobile = () => typeof window.matchMedia === 'function' && window.matchMedia(MOBILE_QUERY).matches
const snapshotTablet = () => typeof window.matchMedia === 'function' && window.matchMedia(TABLET_QUERY).matches
const snapshotWidePanel = () => typeof window.matchMedia === 'function' && window.matchMedia(WIDE_PANEL_QUERY).matches

/** True on a phone-width viewport; follows rotation and resizing. */
export function useIsMobile(): boolean {
  return useSyncExternalStore(subscribeMobile, snapshotMobile, () => false)
}

/** True on a tablet-width viewport (768-1023px); auto-collapses the sidebar to an icon rail. */
export function useIsTablet(): boolean {
  return useSyncExternalStore(subscribeTablet, snapshotTablet, () => false)
}

/** True when >= 1280px: session side panel renders inline rather than as a drawer. */
export function useIsWidePanel(): boolean {
  return useSyncExternalStore(subscribeWidePanel, snapshotWidePanel, () => false)
}
