// A single projection for both surfaces. No execution authority lives here.
export function actions(view, online, busy) {
  const ready = online && !busy && view.owner
  const phase = view.phase
  return {
    compose: ready && (phase === 'idle' || (phase === 'unresolved' && !view.noteRecorded)),
    resolve: phase === 'unresolved',
    stop: ready && ['running', 'pending'].includes(phase),
    offer:
      ready &&
      phase === 'pending' &&
      typeof view.preview === 'string' &&
      view.preview.trim() &&
      view.proposal > 0
        ? view.proposal
        : null,
  }
}
export function message(state, text, id) {
  text = text.trim()
  if (!state.compose || !text) return null
  return state.resolve ? { op: 'resolve', text } : { op: 'send', id, text }
}
export function decision(state, proposal, allow) {
  return proposal && state.offer === proposal
    ? { op: 'approve', id: proposal, allow }
    : null
}
