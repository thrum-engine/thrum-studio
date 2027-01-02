// The engine already measured these exact samples. No fetch, AudioContext, resampling or second FFT.
const scope = (() => {
    const grid = byId('grid'), surface = byId('surface'), probe = byId('probe');
    const picker = byId('source'), range = byId('range'), legend = byId('heat');
    const events = byId('events');
    const atTime = byId('at-time');
    const zoom = byId('zoom'), clear = byId('clear'), span = byId('span'), bounds = byId('bounds');
    const needle = byId('needle'), reading = byId('reading'), repeat = byId('repeat');
    const spectra = data.tracks.map(t => t.spectrum);
    if (!spectra.every(s => s?.columns_base64 && s.rows>0 && s.columns>0) || !(duration>0)) {
        byId('spectrum').hidden = true;
        const skip = () => {};
        return {source:skip, move:skip, reveal:skip, beforePlay:skip, advance:skip, reset:skip, restart:skip,
            toggleRepeat() { sound.loop = !sound.loop; repeat.setAttribute('aria-pressed',sound.loop); }};
    }
    const colours = [[10,12,25],[28,24,66],[70,32,104],[127,40,115],[191,60,92],[241,112,60],[254,184,78],[255,247,189]];
    legend.style.background = 'linear-gradient(90deg,'+colours.map(c=>'rgb('+c+')').join(',')+')';
    // The highest energy in any source is the one reference. Never normalise each solo separately.
    const reference = Math.max(...spectra.map(s=>s.peak_db));
    const bitmap = document.createElement('canvas'), context = grid.getContext('2d');
    const clamp = (x,lo=0,hi=1) => Math.min(hi,Math.max(lo,x));
    const hz = value => Math.round(value)>=1000 ? Number((value/1000).toFixed(2))+' kHz' : Math.round(value)+' Hz';
    if (!sound.setLoop) byId('scope-help').append(' This browser is playing the WAV files. Short repeats can have gaps.');
    const sec = t => stamp(t,timeScale===1000 ? 2 : duration<1 ? 3 : 2)+' '+unit;
    const relative = db => db<=info.floor_db ? 'Below floor' : Math.min(0, db-reference).toFixed(1)+' dB';
    const current = () => pending ? desired : sound.currentTime;
    const timeline = eventTimeline(chooseEvent,current);
    // A media element can round the requested time to the nearest microsecond.
    const sample = 1/spectra[0].rate_hz;
    let info, raw, low, high, row, start=0, end=duration, region=null, anchor=null;
    let hovering=false, repeating=false, drag=null;
    const fraction = t => (t-start)/(end-start);
    const time = x => start+clamp(x)*(end-start);
    const ordinate = f => Math.log(f/low)/Math.log(high/low);
    const frequency = h => low*(high/low)**h;
    const level = (t,h) => {
        const x = Math.min(info.columns-1,Math.floor(clamp(t/duration)*info.columns));
        const y = Math.min(info.rows-1,Math.floor(clamp(h)*info.rows));
        return info.floor_db+raw.charCodeAt(x*info.rows+y)*info.step_db;
    };
    const read = (t,h) => sec(t)+'  ·  ≈ '+hz(frequency(h))+'  ·  '+relative(level(t,h));
    const px = v => (100*v)+'%';
    data.tracks.forEach((t,i) => { add(picker,'option',label(t.stem)).value=i; });
    picker.hidden = !!comparison || data.tracks.length===1;
    picker.onchange = () => select(Number(picker.value));
    function paint() {
        const w=bitmap.width=info.columns, h=bitmap.height=info.rows;
        const ctx = bitmap.getContext('2d'), pixels = ctx.createImageData(w,h);
        const scale=Number(range.value);
        byId('floor').textContent='−'+scale;
        legend.hidden=reference<=info.floor_db;
        const lut = Array.from({length:256},(_,c)=>{
            const db=info.floor_db+info.step_db*c;
            const f=(c===0 ? 0 : clamp(1+(db-reference)/scale))*(colours.length-1);
            const k=Math.min(colours.length-2,Math.floor(f));
            return colours[k].map((v,j)=>v+(colours[k+1][j]-v)*(f-k));
        });
        for (let x=0;x<w;x++) for (let y=0;y<h;y++) {
            const offset=((h-1-y)*w+x)*4;
            const rgb=lut[raw.charCodeAt(x*h+y)];
            pixels.data[offset]=rgb[0];
            pixels.data[offset+1]=rgb[1];
            pixels.data[offset+2]=rgb[2];
            pixels.data[offset+3]=255;
        }
        ctx.putImageData(pixels,0,0);
        draw();
    }
    function draw() {
        if (!info) return;
        const ratio=Math.min(3,window.devicePixelRatio || 1);
        grid.width=Math.max(1,Math.round(surface.clientWidth*ratio));
        grid.height=Math.max(1,Math.round(surface.clientHeight*ratio));
        context.drawImage(bitmap,start/duration*bitmap.width,0,(end-start)/duration*bitmap.width,
            bitmap.height,0,0,grid.width,grid.height);
        const axis=byId('axis');
        axis.replaceChildren();
        const frames=Math.max(1,Math.round((end-start)/sample));
        const steps=clamp(Math.floor(surface.clientWidth/92),1,Math.min(frames,10));
        const dp=clamp(1-Math.floor(Math.log10((end-start)*timeScale/steps)),0,5);
        for (let i=0;i<=steps;i++) {
            const s=time(i/steps);
            add(axis,'span',Number(stamp(s,dp))+unit).style.left=px(i/steps);
        }
        grid.setAttribute('aria-valuemin',start);
        grid.setAttribute('aria-valuemax',end);
        timeline.draw(start,end);
        updateRegion();
        move(current());
    }
    function bands() {
        const list=byId('bands');
        list.replaceChildren();
        byId('method').textContent='Levels are relative to the brightest cell across all sources. Each band shows its strongest point. Select one to hear it. The '+info.window_frames+'-sample Hann window spans '+(info.window_frames/ info.rate_hz*1000).toFixed(1)+' ms at '+info.rate_hz/1000+' kHz. Frequency estimates are approximate.';
        for (const b of info.bands) {
            const t=clamp(b.at_second-info.from,0,duration);
            const button=add(list,'button');
            add(button,'b',b.range_hz.map(hz).join(' – '));
            add(button,'small',relative(b.peak_db)+' at '+sec(t));
            add(button,'small','Near '+hz(b.near_hz));
            button.onclick=()=>{
                reset();
                row=ordinate(b.near_hz);
                jump(Math.max(0,t-.2));
                play();
            };
        }
        if (!list.childElementCount) add(list,'span','No energy above the analysis floor.','muted');
    }
    function eventName(event) {
        return event.cue ? cueName(event)+' · '+event.asset : event.asset;
    }
    // The listener orders plays by start time. A name here means simultaneous with
    // the probe, not necessarily responsible for the energy at its frequency.
    function eventsAt(t) {
        const names=new Map();
        for (const event of data.tracks[picker.value].events) {
            if (event.start>t) break;
            if (event.end<=t) continue;
            const name=eventName(event);
            names.set(name,(names.get(name)||0)+1);
        }
        const lines=Array.from(names,([name,n])=>n===1 ? name : name+' ×'+n);
        if (lines.length>3) lines.splice(3,lines.length-3,'+'+(lines.length-3)+' more');
        return lines.join('\n');
    }
    function chooseEvent(event) {
        reset();
        const from=clamp(event.start-.1,0,duration);
        mark(from,clamp(event.end+.2,from,duration));
        jump(from);
        play();
    }
    function eventMenu(plays) {
        timeline.show(plays);
        events.replaceChildren();
        events.hidden=!plays.length;
        add(events,'option','Jump to event…').value='';
        const used=new Map();
        for (const [i,event] of plays.entries()) {
            const title=sec(event.start)+' – '+sec(event.end)+' · '+eventName(event);
            const count=(used.get(title)||0)+1;
            used.set(title,count);
            add(events,'option',count===1 ? title : title+' ('+count+')').value=i;
        }
        events.onchange=()=>{
            if (events.value==='') return;
            const event=plays[Number(events.value)];
            events.value='';
            chooseEvent(event);
            grid.focus({preventScroll:true});
        };
    }
    function source(i) {
        info=spectra[i]; raw=atob(info.columns_base64);
        [low,high]=info.hz;
        row ??= ordinate(1000);
        picker.value=i;
        eventMenu(data.tracks[i].events);
        byId('frequencies').replaceChildren();
        byId('rules').replaceChildren();
        for (const f of [100,250,500,1000,2000,5000,10000]) {
            if (f<low || f>high) continue;
            const top=px(1-ordinate(f));
            add(byId('frequencies'),'span',hz(f)).style.top=top;
            add(byId('rules'),'i').style.top=top;
        }
        hideProbe();
        bands();
        paint();
    }
    function cursor(t) {
        const x=fraction(t);
        needle.hidden=t<start-sample || t>end+sample;
        needle.style.left='min(calc(100% - 2px), '+px(clamp(x))+')';
    }
    function move(t) {
        if (!info) return;
        cursor(t);
        timeline.move(t);
        if (!hovering) reading.textContent=read(t,row);
        grid.setAttribute('aria-valuenow',clamp(t,start,end));
        grid.setAttribute('aria-valuetext',read(t,row));
    }
    function showProbe(t,h) {
        hovering=true;
        const x=fraction(t);
        probe.hidden=false;
        probe.style.left=px(x);
        probe.style.setProperty('--plot',surface.clientWidth+'px');
        probe.style.setProperty('--back',(-x*surface.clientWidth)+'px');
        probe.firstChild.style.top=px(1-h);
        reading.textContent=read(t,h);
        const names=eventsAt(t);
        atTime.hidden=!names;
        if (names) {
            atTime.classList.toggle('right',x<.5);
            atTime.classList.toggle('bottom',h>.5);
            if (atTime.textContent!==names) atTime.textContent=names;
            if (Math.abs(t-current())<=sample) {
                grid.setAttribute('aria-valuetext',reading.textContent+' · '+names);
            }
        }
    }
    function hideProbe() {
        hovering=false;
        probe.hidden=atTime.hidden=true;
        move(current());
    }
    function updateRegion() {
        span.hidden=bounds.hidden=!region;
        if (region) {
            span.style.left=px(fraction(region[0]));
            span.style.right=px(1-fraction(region[1]));
            const digits=clamp(1-Math.floor(Math.log10((region[1]-region[0])*timeScale)),2,5);
            bounds.textContent=region.map(t=>stamp(t,digits)+' '+unit).join(' – ');
        }
        zoom.disabled=!region || region[1]-region[0]>=end-start-1e-6;
        clear.disabled=!region && start===0 && end===duration;
        if (!drag) {
            if (sound.setLoop) sound.setLoop(repeating ? region || [0,duration] : null);
            else sound.loop=repeating && !region;
        }
        repeat.setAttribute('aria-pressed',repeating);
        repeat.setAttribute('aria-label', region?'Repeat selection':'Repeat');
    }
    function reset() {
        start=0; end=duration; anchor=region=null;
        hideProbe();
        draw();
    }
    function reveal(t) {
        if (t<start || t>end || (region&&(t<region[0]||t>region[1]))) reset();
    }
    function mark(a,b) {
        const next=[Math.min(a,b),Math.max(a,b)];
        region=next[1]-next[0]>=Math.max(sample,Math.min(.04,(end-start)/24)) ? next : null;
        updateRegion();
    }
    function point(e) {
        const rect=surface.getBoundingClientRect();
        return [time((e.clientX-rect.left)/rect.width),clamp(1-(e.clientY-rect.top)/rect.height)];
    }
    grid.onpointerdown=e=>{
        if (!e.isPrimary || e.button!==0) return;
        grid.setPointerCapture(e.pointerId);
        grid.focus({preventScroll:true});
        const [t,h]=point(e);
        drag={id:e.pointerId,x:e.clientX,from:t,before:region};
        showProbe(t,h);
    };
    grid.onpointermove=e=>{
        if (!e.isPrimary) return;
        const [t,h]=point(e);
        showProbe(t,h);
        if (drag && drag.id===e.pointerId && Math.abs(e.clientX-drag.x)>4) mark(drag.from,t);
    };
    grid.onpointerup=e=>{
        if (drag?.id!==e.pointerId) return;
        const [t,h]=point(e);
        row=h; anchor=null;
        const {x,from}=drag;
        drag=null;
        if (Math.abs(e.clientX-x)>4) mark(from,t);
        else if (region && (t<region[0]||t>region[1])) { region=null; updateRegion(); }
        else updateRegion();
        jump(Math.abs(e.clientX-x)>4 && region ? region[0] : t);
        if (e.pointerType!=='mouse') hideProbe();
    };
    grid.onpointercancel=()=>{
        if (drag) { region=drag.before; drag=null; updateRegion(); }
        hideProbe();
    };
    grid.onpointerleave=()=>{ if (!drag) hideProbe(); };
    grid.onblur=hideProbe;
    grid.onkeydown=e=>{
        const t=clamp(current(),start,end);
        if (e.key==='Escape') reset();
        else if (e.key==='ArrowUp'||e.key==='ArrowDown') {
            row=clamp(row+(e.key==='ArrowUp'?1:-1)/24);
            move(t);
            showProbe(t,row);
        } else if (['ArrowLeft','ArrowRight','Home','End'].includes(e.key)) {
            const delta=Math.max(sample,Math.min(.1,(end-start)/20));
            const next=e.key==='Home'?start:e.key==='End'?end:
                clamp(t+(e.key==='ArrowLeft'?-delta:delta),start,end);
            if (e.shiftKey) { anchor??=t; mark(anchor,next); }
            else { anchor=region=null; updateRegion(); }
            jump(next);
            showProbe(next,row);
        } else return;
        e.preventDefault();
    };
    zoom.onclick=()=>{ if (region) { [start,end]=region; hideProbe(); draw(); } };
    clear.onclick=reset;
    range.onchange=paint;
    new ResizeObserver(draw).observe(surface);
    function beforePlay() {
        hideProbe();
        if (region && (current()<region[0]-sample || current()>=region[1]-sample)) jump(region[0]);
    }
    function advance(t) {
        if (repeating && region && !sound.setLoop && !drag && t>=region[1]-sample) jump(region[0]);
        else if (!drag && t>end && end<duration) reset();
    }
    function restart() {
        if (!repeating || !region) return false;
        jump(region[0]); play();
        return true;
    }
    function toggleRepeat() {
        repeating=!repeating;
        updateRegion();
        if (repeating && region && !sound.paused) beforePlay();
    }
    return {source,move,advance,reset,reveal,beforePlay,restart,toggleRepeat};
})();
