// Native file playback remains available for large captures and older browsers.
// In an embedded review the audio device loops the samples, independent of the UI frame rate.
function player(native) {
    const sources = data.tracks.map((_,i)=>byId('pcm-'+i));
    if (!window.AudioContext || !window.AudioBuffer || !window.DecompressionStream ||
            !sources.every(Boolean)) return native;
    const rate = 48000;
    // Load both takes before the first A/B switch. A large bank of solos still decodes one at a time.
    const takes = data.comparison ? Promise.all(sources.map(decode)) : null;
    const snapped = t => Math.max(0, Math.round(t*rate))/rate;
    let context, gain, node, buffer, loading=0;
    let paused=true, level=1, region=null, offset=0, started=0;
    async function decode(source) {
        const binary = atob(source.textContent);
        const compressed = new Uint8Array(binary.length);
        for (let i=0;i<binary.length;i++) compressed[i]=binary.charCodeAt(i);
        const raw = new Blob([compressed]).stream().pipeThrough(new DecompressionStream('gzip'));
        const pcm = new DataView(await new Response(raw).arrayBuffer());
        const out = new AudioBuffer({numberOfChannels:2, length:pcm.byteLength/4, sampleRate:rate});
        for (let c=0;c<2;c++) {
            const channel=out.getChannelData(c);
            for (let i=0;i<channel.length;i++) channel[i]=pcm.getInt16(i*4+c*2,true)/32768;
        }
        return out;
    }
    function position() {
        if (!node) return offset;
        const t=offset+Math.max(0,context.currentTime-started);
        if (region && t>=region[1]) return region[0]+(t-region[0])%(region[1]-region[0]);
        return Math.min(t,buffer.duration);
    }
    function stop() {
        if (!node) return;
        node.onended=null;
        node.stop();
        node.disconnect();
        node=null;
    }
    function start() {
        if (paused || !buffer) return;
        if (region && (offset<region[0] || offset>=region[1])) offset=region[0];
        const voice=context.createBufferSource();
        voice.buffer=buffer;
        if (region) {
            voice.loop=true;
            [voice.loopStart,voice.loopEnd]=region;
        }
        voice.connect(gain);
        voice.onended=()=>{
            if (node!==voice) return;
            offset=buffer.duration;
            paused=true;
            node=null;
            voice.disconnect();
            output.ontimeupdate();
            output.onended();
        };
        node=voice;
        started=context.currentTime;
        node.start(started,offset);
    }
    const output={
        get paused(){return paused;},
        get duration(){return buffer?.duration||0;},
        get readyState(){return buffer?4:0;},
        get currentTime(){return position();},
        set currentTime(t){
            offset=snapped(Math.min(t,this.duration));
            stop(); start();
        },
        get volume(){return level;},
        set volume(v){
            level=v;
            if (gain) gain.gain.setTargetAtTime(v,context.currentTime,.005);
        },
        setLoop(span){
            const bounds=span?.map(snapped) || null;
            if (bounds?.[0]===region?.[0] && bounds?.[1]===region?.[1]) return;
            offset=position();
            stop();
            region=bounds;
            start();
        },
        set src(file){
            const id=++loading;
            stop();
            buffer=null; paused=true; offset=0;
            const i=data.tracks.findIndex(t=>t.stem+'.wav'===file);
            const next=takes ? takes.then(pair=>pair[i]) : decode(sources[i]);
            next.then(result=>{
                if (loading!==id) return;
                buffer=result;
                this.onloadedmetadata();
            }).catch(()=>{
                if (loading===id) { this.pause(); this.onerror(); }
            });
        },
        async play(){
            if (!context) {
                context=new AudioContext({sampleRate:rate});
                gain=context.createGain();
                gain.gain.value=level;
                gain.connect(context.destination);
            }
            const resumed=context.resume();
            if (paused) {
                paused=false;
                if (offset>=this.duration) offset=0;
                start();
                this.onplay();
            }
            await resumed;
        },
        pause(){
            if (paused) return;
            offset=position();
            stop(); paused=true;
            this.onpause();
            this.ontimeupdate();
        }
    };
    return output;
}
