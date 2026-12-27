import { actions, message, decision } from './actions.mjs'

const el = (id) => document.getElementById(id)
const code = location.hash.slice(1)
history.replaceState(null, '', '/')
let token,
  view = { phase: 'loading', cursor: 0 },
  busy = false,
  online = false,
  end = false
let issue = '',
  timer,
  active,
  queue = Promise.resolve()
const labels = {
  __proto__: null,
  user: '我',
  assistant: '助手',
  read: '读取',
  denied: '操作被拒绝',
  proposal: '提案记录',
  decision: '审批',
  failed: '验证或执行失败',
  result: '执行结果',
  finish: '本轮结束',
  stop: '停止',
  title: '会话标题',
  note: '用户备注',
  settled: '执行方确认',
  input_commit: '本地收录',
}
const narrow = matchMedia('(max-width:760px)')
function panel(show) {
  el('panel').hidden = !show
  el('toggle').setAttribute('aria-expanded', String(show))
  el('feed').inert = el('dock').inert = narrow.matches && show
}
panel(!narrow.matches)
narrow.addEventListener('change', () => panel(!narrow.matches))
el('toggle').onclick = () => panel(el('panel').hidden)

function info(v) {
  for (const key of ['model', 'root', 'command', 'session', 'plugin'])
    el(key).textContent = v[key]
  const project = v.root.split('/').pop() || '/'
  el('project').textContent = project
  el('name').textContent = project + ' · 修复任务'
  el('privacy').textContent = v.privacy
  for (const file of v.files) {
    const row = document.createElement('div')
    const badge = document.createElement('span')
    const split = file.indexOf(' ')
    badge.textContent = file.slice(0, split)
    row.append(badge, document.createTextNode(file.slice(split + 1)))
    el('files').append(row)
  }
  el('sample').hidden = !v.model.startsWith('本地练习')
}
const feed = el('feed')
let follow = true
function bottom() {
  follow = true
  el('latest').hidden = true
  feed.scrollTop = feed.scrollHeight
}
function nearBottom() {
  return feed.scrollTop + feed.clientHeight >= feed.scrollHeight - 40
}
feed.onscroll = () => {
  follow = nearBottom()
  el('latest').hidden = follow
}
new ResizeObserver(() => {
  if (follow) bottom()
}).observe(feed)
el('latest').onclick = bottom
function append(line) {
  const item = document.createElement('article')
  item.className = line.kind
  item.id = 'line-' + line.sequence
  const heading = document.createElement('h3')
  heading.textContent = labels[line.kind] || '记录'
  const number = document.createElement('small')
  number.textContent = '#' + line.sequence
  heading.append(number)
  const content = document.createElement(
    ['read', 'proposal', 'failed', 'result'].includes(line.kind)
      ? 'pre'
      : 'div',
  )
  content.textContent = line.text
  item.append(heading, content)
  el('lines').append(item)
}
function controls() {
  const s = actions(view, online, busy)
  const pending = view.phase === 'pending'
  el('input').disabled = !s.compose
  el('input').placeholder = s.resolve
    ? (view.noteRecorded ? '已记录备注，等待执行方确认' : '写一条备注，执行结果仍需原执行方确认…')
    : '描述需要修复的问题…'
  el('send').disabled = !s.compose || !el('input').value.trim()
  el('send').textContent = s.resolve ? '记录备注' : '发送'
  el('send').hidden = el('input').hidden = [
    'pending',
    'running',
    'stopping',
  ].includes(view.phase)
  el('cancel').hidden = !['pending', 'running'].includes(view.phase)
  el('cancel').disabled = !s.stop
  el('shortcut').textContent = el('input').hidden
    ? 'Esc 停止整轮任务'
    : 'Ctrl + Enter 提交'
  el('approval').hidden = !pending
  el('allow').disabled = el('deny').disabled = !s.offer || active !== s.offer
  el('status').textContent = online ? view.status : end ? '未绑定' : '连接中断'
  el('warning').hidden = !issue
  el('warning').textContent = issue
}
function render(next) {
  const first = !view.session
  if (first) follow = true
  if (first) info(next)
  el('empty').hidden = !!next.cursor
  next.lines.forEach(append)
  el('draft').textContent = next.draft
  el('work').hidden = !next.work
  el('work').classList.toggle('verified', next.verified)
  el('work').textContent = next.work
  const newOffer = next.proposal && view.proposal !== next.proposal
  if (view.proposal !== next.proposal) {
    if (view.proposal) el('line-' + view.proposal).hidden = false
    const id = next.proposal
    if (id) el('line-' + id).hidden = true
    active = null
    el('preview').textContent = next.preview || ''
    el('preview').scrollTop = 0
    el('number').textContent = '请核对提案 #' + id
    if (id) {
      for (const name of ['allow', 'deny']) {
        el(name).onclick = (e) => {
          if (e.detail < 2 && active === id)
            send(decision(actions(view, online, busy), id, name === 'allow'))
        }
      }
      // Do not let a second click fall through to a new offer.
      setTimeout(() => {
        if (view.proposal === id) {
          active = id
          controls()
        }
      }, 550)
    }
  }
  view = next
  controls()
  if (newOffer) {
    if (narrow.matches) panel(false)
    el('preview').focus()
  }
  if (follow) bottom()
  if (first && next.phase === 'idle') el('input').focus({ preventScroll: true })
}

class Rejected extends Error {}
async function post(path, body) {
  const headers = { 'Content-Type': 'application/json' }
  if (token) headers.Authorization = 'Bearer ' + token
  const reply = await fetch('/v1/' + path, {
    method: 'POST',
    headers,
    body: JSON.stringify(body),
    redirect: 'error',
    credentials: 'omit',
    signal: AbortSignal.timeout(14000),
  })
  if (!reply.ok) throw new Rejected(String(reply.status))
  return reply.json()
}
function update(req) {
  clearTimeout(timer)
  queue = queue.then(async () => {
    if (end) return
    let writing = !!req
    try {
      if (!token) {
        if (!code) throw new Rejected('403')
        token = (await post('bind', { code })).token
      }
      if (req) {
        const receipt = await post('rpc', req)
        writing = false
        issue = receipt.fresh ? '' : '此前已受理，请查看记录。'
        if (req.op === 'send' || req.op === 'resolve') el('input').value = ''
      }
      const next = await post('rpc', { op: 'view', after: view.cursor })
      if (!online && !issue.includes('核对记录')) issue = ''
      online = true
      render(next)
    } catch (error) {
      if (!token || (error instanceof Rejected && error.message === '403')) {
        end = true
        online = false
        issue =
          '链接已用、失效或缺失。请重启应用并核对记录，已提交的操作可能已执行。'
      } else if (
        error instanceof Rejected &&
        ['400', '409'].includes(error.message)
      ) {
        issue =
          error.message === '400'
            ? '输入无效。任务最多 16384 字节，备注最多 512 字节。'
            : '操作已过期或冲突，请查看最新记录。'
      } else {
        online = false
        if (writing && (req.op === 'send' || req.op === 'resolve'))
          el('input').value = ''
        if (writing || issue.includes('核对记录'))
          issue = '操作结果不明，请核对记录。不会自动重发。'
        else
          issue = '连接中断，正在重连。若已关闭服务，请重新启动并打开新链接。'
      }
    } finally {
      if (req) busy = false
      controls()
      if (!end && !busy)
        timer = setTimeout(
          () => update(),
          !online ? 1100 : view.phase === 'idle' ? 850 : 180,
        )
    }
  })
}
function send(req) {
  if (!req || busy || !online) return
  busy = true
  bottom()
  controls()
  update(req)
}
function submit() {
  send(
    message(
      actions(view, online, busy),
      el('input').value,
      crypto.randomUUID(),
    ),
  )
}
el('input').oninput = controls
el('sample').onclick = () => {
  el('input').value = '修复 addition.py 的加法，拒绝后再申请一次。'
  el('input').focus()
  controls()
}
el('send').onclick = submit
el('cancel').onclick = () => send({ op: 'cancel' })
document.addEventListener('keydown', (e) => {
  if (e.isComposing || e.repeat) return
  if (e.key === 'Escape') {
    if (narrow.matches && !el('panel').hidden) panel(false)
    else if (actions(view, online, busy).stop) el('cancel').click()
  }
  if (e.key === 'Enter' && e.ctrlKey && e.target === el('input')) {
    e.preventDefault()
    submit()
  }
})
update()
