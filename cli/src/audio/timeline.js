function cueName(event) {
    const cue=event.cue;
    return cue ? cue.name+(cue.source==='0' ? '' : ' ['+cue.source+']') : event.asset;
}

// Keep labels, marks and the playhead on the same clock as the selected recording.
function eventTimeline(choose, current) {
    const list=byId('timeline'), toggle=byId('show-events');
    let open=matchMedia('(min-width:861px)').matches;
    let plays=[], rows=[], start=0, end=0, last=-1, next=-1;
    function show(events) {
        plays=events;
        end=-1;
        toggle.hidden=!events.length;
    }
    function draw(from,to,force=false) {
        if (!force && from===start && to===end) return;
        start=from; end=to;
        rows=[];
        last=next=-1;
        list.replaceChildren();
        toggle.setAttribute('aria-expanded',open);
        list.hidden=!open || !plays.length;
        if (list.hidden) return;
        const groups=new Map();
        for (const event of plays) {
            if (event.end<=start || event.start>=end) continue;
            const name=cueName(event);
            if (!groups.has(name)) groups.set(name,[]);
            groups.get(name).push(event);
        }
        if (!groups.size) add(list,'span','No events in this span.','muted');
        for (const [name,events] of groups) {
            const button=add(list,'button');
            const label=events[0].cue ? name : name.split('/').pop();
            add(button,'b',label);
            button.title=name+' · Select a mark or use the label to hear the next event.';
            button.setAttribute('aria-label','Play next '+name+' event');
            const bar=add(button,'span');
            const markers=events.map(event=>{
                const marker=add(bar,'i');
                const left=Math.max(start,event.start);
                marker.style.left=100*(left-start)/(end-start)+'%';
                marker.style.width=100*(Math.min(end,event.end)-left)/(end-start)+'%';
                return {marker,event};
            });
            rows.push({button,markers});
            button.onclick=e=>{
                const rect=bar.getBoundingClientRect();
                if (!e.detail || e.clientX<rect.left) {
                    choose(events.find(event=>event.start>current()+.1) || events[0]);
                    return;
                }
                const t=start+(end-start)*(e.clientX-rect.left)/rect.width;
                const distance=event=>Math.max(0,event.start-t,t-event.end);
                choose(events.reduce((a,b)=>distance(a)<=distance(b) ? a : b));
            };
        }
        move(current());
    }
    function move(t) {
        if (list.hidden) return;
        list.style.setProperty('--pin',100*(t-start)/(end-start)+'%');
        if (t>=last && t<next) return;
        last=t; next=Infinity;
        for (const {button,markers} of rows) {
            let active=false;
            for (const {marker,event} of markers) {
                const live=event.start<=t && t<event.end;
                marker.classList.toggle('live',live);
                marker.classList.toggle('past',event.end<=t);
                if (live) active=true;
                if (event.end>t) next=Math.min(next,live ? event.end : event.start);
            }
            button.classList.toggle('live',active);
        }
    }
    toggle.onclick=()=>{open=!open; draw(start,end,true);};
    return {show,draw,move};
}
