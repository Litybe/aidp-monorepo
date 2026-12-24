import { useState } from 'react'

const ROBOT = <img src={`${import.meta.env.BASE_URL}favicon.svg`} alt="" width={24} height={24} className="[image-rendering:pixelated]" />
const PIXEL = 'size-[5px] bg-accent'

/** The looks of « the agent is working »: a few steps a second, `opacity` and `transform` only. */
const LOOKS = [
  // The robot's prompt blinks: a dark cell covers its cursor.
  <span key="cursor" className="relative">
    {ROBOT}
    <span className="absolute top-[43.75%] left-1/2 h-[6.25%] w-[18.75%] animate-[s-blink_1.1s_steps(1)_infinite] bg-[#0f2a1f]" />
  </span>,
  <span key="hop" className="animate-[s-hop_1s_steps(1)_infinite]">{ROBOT}</span>,
  <span key="pixels" className="flex gap-[3px]">
    {[0, 300, 600].map((delay) => <span key={delay} className={`${PIXEL} animate-[s-pixel_.9s_steps(1)_infinite]`} style={{ animationDelay: `${delay}ms` }} />)}
  </span>,
  <span key="bars" className="flex h-4 items-end gap-[3px]">
    {[0, -400, -800].map((delay) => <span key={delay} className="h-full w-[5px] origin-bottom animate-[s-bar_1.2s_steps(1)_infinite] bg-accent" style={{ animationDelay: `${delay}ms` }} />)}
  </span>,
  <span key="orbit" className="relative size-[13px]">
    {['top-0 left-0', 'top-0 right-0', 'right-0 bottom-0', 'bottom-0 left-0'].map((corner) => <span key={corner} className={`${PIXEL} absolute opacity-25 ${corner}`} />)}
    <span className={`${PIXEL} absolute top-0 left-0 animate-[s-orbit_1.2s_steps(1)_infinite]`} />
  </span>,
]

/** « … travaille… » under the conversation: one of the looks, drawn at random each time the agent starts working. */
export function WorkIndicator({ agent }: { agent: string }) {
  const [look] = useState(() => LOOKS[Math.floor(Math.random() * LOOKS.length)])
  return (
    <p className="mt-4 flex min-h-6 items-center gap-2.5 text-[13px] leading-5 text-ink-faint" role="status">
      <span aria-hidden="true" className="grid w-6 shrink-0 place-items-center">{look}</span>
      {agent} travaille…
    </p>
  )
}
