/*
MIT License

Copyright (c) 2026 Fragma UI contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
*/
import {Volume2,VolumeX} from 'lucide-react'
import {Optic} from './Optic'

export function TideVolume({volume,muted,toggle,change}:{volume:number,muted:boolean,toggle:()=>void,change:(n:number)=>void}){
 const n=Math.max(0,volume)
 return <div className="tide">
  <label className="pane">
   <Optic liquid blur={5} tint="#10172777"/>
   <i style={{height:n+'%'}}/>
   {muted||!n?<VolumeX/>:<Volume2/>}
   <input type="range" min={0} max={100} disabled={volume<0} aria-label="Âm lượng hệ thống" aria-valuetext={n+'%'} value={n} onChange={e=>change(Number(e.target.value))}/>
  </label>
  <button title={muted?'Bật tiếng':'Tắt tiếng'} aria-pressed={muted} disabled={volume<0} onClick={toggle}>{volume<0?'—':n+'%'}</button>
 </div>
}
