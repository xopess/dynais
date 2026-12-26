#pragma once
#include "capture_graph.h"
#include "spectrum.h"
#include <spa/param/audio/format-utils.h>
#include <QLibrary>
#include <QDebug>
#include <memory>

namespace dynais {
// The existing PipeWire loop owns stream creation, callbacks and teardown.
// Do not opt into RT_PROCESS. Windowing and FFT run after pw_loop_iterate.
class SpectrumStream {
    QLibrary &lib;
    pw_core *core;
    const capture::Graph &graph;
    pw_stream *stream=nullptr;
    spa_hook listener{};
    pw_stream_events events{};
    std::unique_ptr<Spectrum> dsp;
    uint64_t revision=0;
    bool streaming=false,clear=false;
    uint32_t node=PW_ID_ANY;
    decltype(&::pw_stream_dequeue_buffer) dequeue=nullptr;
    decltype(&::pw_stream_queue_buffer) enqueue=nullptr;
    decltype(&::pw_stream_get_node_id) nodeId=nullptr;
    decltype(&::pw_stream_destroy) destroy=nullptr;
    void process() {
        auto *buffer=dequeue(stream);
        if (!buffer) return;
        auto *b=buffer->buffer;
        // Even a misconfigured session manager may only feed a sink monitor.
        if (b && b->n_datas==1 && streaming && graph.sinkOnly(node)) {
            const auto &d=b->datas[0];
            const auto *chunk=d.chunk;
            if (d.data && chunk && chunk->offset<=d.maxsize && chunk->size<=d.maxsize-chunk->offset &&
                !(chunk->flags & SPA_CHUNK_FLAG_CORRUPTED) && (chunk->stride==0 || chunk->stride==8)) {
                auto n=std::min(chunk->size/8u,8192u);
                dsp->push(static_cast<const uint8_t*>(d.data)+chunk->offset+chunk->size/8u*8-n*8,n);
            }
        }
        enqueue(stream,buffer);
    }
    void close(){
        if(stream){
            spa_hook_remove(&listener);
            destroy(stream);
            stream=nullptr;
        }
        dsp.reset();
        node=PW_ID_ANY;
        streaming=false;
        clear=false;
    }
  public:
    SpectrumStream(QLibrary &library,pw_core *c,const capture::Graph &g):lib(library),core(c),graph(g){}
    ~SpectrumStream(){close();}
    void setDemand(uint64_t value) {
        if (value==revision) return;
        close();
        revision=value;
        int bands=value&255;
        if (!bands) return;
#define PW_SYM(f) reinterpret_cast<decltype(&::f)>(lib.resolve(#f))
        auto properties=PW_SYM(pw_properties_new);
        auto create=PW_SYM(pw_stream_new);
        auto listen=PW_SYM(pw_stream_add_listener);
        auto connectStream=PW_SYM(pw_stream_connect);
        dequeue=PW_SYM(pw_stream_dequeue_buffer);
        enqueue=PW_SYM(pw_stream_queue_buffer);
        nodeId=PW_SYM(pw_stream_get_node_id);
        destroy=PW_SYM(pw_stream_destroy);
#undef PW_SYM
        if(!properties || !create || !listen || !connectStream || !dequeue || !enqueue || !nodeId || !destroy) return;
        auto *props=properties(PW_KEY_MEDIA_TYPE,"Audio",PW_KEY_MEDIA_CATEGORY,"Capture",
                     PW_KEY_MEDIA_ROLE,"Music",PW_KEY_NODE_NAME,"dynais.spectrum",
                     PW_KEY_STREAM_CAPTURE_SINK,"true",PW_KEY_NODE_PASSIVE,"true",nullptr);
        if(!props) return;
        stream=create(core,"DynaIS",props);
        if(!stream) return;
        dsp=std::make_unique<Spectrum>(bands);
        events.version=PW_VERSION_STREAM_EVENTS;
        events.state_changed=[](void *data,pw_stream_state,pw_stream_state state,const char *error){
            if (state == PW_STREAM_STATE_ERROR)
                qWarning("DynaIS PipeWire spectrum: %.256s", error ? error : "stream error");
            auto &s=*static_cast<SpectrumStream *>(data);
            s.streaming=state==PW_STREAM_STATE_STREAMING;
            if(s.streaming) s.node=s.nodeId(s.stream);
            else s.clear=true;
        };
        events.process=[](void *data){static_cast<SpectrumStream*>(data)->process();};
        listen(stream,&listener,&events,this);
        alignas(8) uint8_t bytes[1024];
        spa_pod_builder builder=SPA_POD_BUILDER_INIT(bytes,sizeof bytes);
        spa_audio_info_raw format{};
        format.format=SPA_AUDIO_FORMAT_F32;
        format.rate=Spectrum::rate;
        format.channels=2;
        format.position[0]=SPA_AUDIO_CHANNEL_FL; format.position[1]=SPA_AUDIO_CHANNEL_FR;
        const spa_pod *param=spa_format_audio_raw_build(&builder,SPA_PARAM_EnumFormat,&format);
        if(!param || connectStream(stream,PW_DIRECTION_INPUT,PW_ID_ANY,
             pw_stream_flags(PW_STREAM_FLAG_AUTOCONNECT|PW_STREAM_FLAG_MAP_BUFFERS),&param,1)<0) close();
    }
    bool frame(QVariantList &out){
        if(!dsp) return false;
        if(clear){clear=false;return true;}
        if(!streaming || !dsp->analyze())return false;
        out.reserve(dsp->count);
        for(int i=0;i<dsp->count;++i)out.append(dsp->levels[i]);
        return true;
    }
};
}
