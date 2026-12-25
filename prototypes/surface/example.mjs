import {actions, message, decision} from '../../web/actions.mjs'
import {fake} from './fake.mjs'
const api = fake()
const initial = await api({op:'view',after:0})
await api(message(actions(initial,true,false),'修复加法','demo'))
const pending=await api({op:'tick'})
console.log(pending.preview)
const choice = decision(actions(pending,true,false),pending.proposal,false)
console.log((await api(choice)).status)
console.log((await api({op:'tick'})).status)
