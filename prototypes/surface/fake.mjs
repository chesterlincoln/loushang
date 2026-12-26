// tick and fault are fixture-only worker controls.
export function fake() {
  const view={phase:'idle',owner:true,status:'就绪'}
  let next=7
  const lines=[]
  const ids=new Set()
  function move(phase,status) {
    Object.assign(view,{phase,status,proposal:null,preview:null})
    if(phase==='pending')
      Object.assign(view,{proposal:next++,preview:'修改 sum.py\n-a-b\n+a+b'})
    lines.push(status)
  }
  return async req=>{
    if(req.op==='send' && view.phase==='idle' && req.id&&!ids.has(req.id)){
      ids.add(req.id)
      move('running','生成中')
    } else if(req.op==='approve' && view.phase==='pending' && req.id===view.proposal)
      move('running',req.allow?'已批准':'已拒绝')
    else if(req.op==='cancel' && ['running','pending'].includes(view.phase))
      move('stopping','收尾中')
    else if(req.op==='tick' && view.phase==='running' && view.status==='生成中') move('pending','待审批')
    else if(req.op==='tick' && ['running','stopping'].includes(view.phase))
      move('idle',view.status==='已批准'?'已写入':'未修改')
    else if(req.op==='unknown') move('unresolved','等待执行方确认')
    else if(req.op==='resolve' && view.phase==='unresolved' && !view.noteRecorded && req.text.trim()) {
      view.noteRecorded=true
      move('unresolved','已记录备注，仍待执行方确认')
    }
    else if(req.op==='fault') move('fault','请退出重开')
    else if(req.op!=='view') throw Error('stale')
    return {...view,lines:lines.slice(req.after||0),cursor:lines.length}
  }
}
