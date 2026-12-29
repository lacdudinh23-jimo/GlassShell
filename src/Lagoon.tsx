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
import {useState,useRef,useEffect,Children,type ReactNode} from 'react'

export function Lagoon({children,selected,vertical=false,group='tabs'}:{
 children:ReactNode;selected:number;vertical?:boolean;group?:string
}){
 const [hover,point]=useState(-1)
 const index=hover<0?selected:hover
 const last=useRef(Math.max(0,index))
 const count=Math.max(1,Children.toArray(children).length)
 const slot=Math.min(count-1,index<0?last.current:index)
 const host=useRef<HTMLDivElement>(null)
 useEffect(()=>{last.current=slot},[slot])

 const start=100*slot/count+'%',end=100*(count-slot-1)/count+'%'
 function locate(target:EventTarget){
  const button=(target as Element).closest('button')
  if(button)point(Array.prototype.indexOf.call(host.current!.children,button)-1)
 }
 return <div ref={host} className={'lagoon '+group} data-vertical={vertical}
  onPointerOver={e=>locate(e.target)} onPointerLeave={()=>point(-1)}
  onFocus={e=>locate(e.target)} onBlur={()=>point(-1)}>
  <i aria-hidden="true" data-forward={slot>=last.current} style={{opacity:index<0?0:1,...vertical?{top:start,bottom:end}:{left:start,right:end}}}/>
  {children}
 </div>
}

