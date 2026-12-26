// Synthetic PipeWire metadata only. No camera, microphone or server required.
#include "../crates/dynais-daemon/cpp/capture_graph.h"
#include <cassert>

int main() {
    dynais::capture::Graph graph;
    auto node = [&](uint32_t id, const char *type, const char *name) -> auto & {
        auto &n = graph.objects[id];
        n.token = id;
        n.active = true;
        n.klass = type;
        n.name = name;
        return n;
    };
    auto link = [&](uint32_t id, uint32_t from, uint32_t to) {
        auto &l = graph.objects[id];
        l.active = true;
        l.from = from;
        l.to = to;
    };
    auto &mic = node(1, "Audio/Source", "headset");
    node(2, "Video/Source", "video").api = "libcamera";
    node(3, "Stream/Output/Video", "kwin_screencast");
    node(4, "Audio/Source", "speakers.monitor");
    node(5, "Stream/Input/Audio", "recorder");
    node(6, "Stream/Input/Audio", "meeting");
    node(7, "Stream/Input/Video", "browser");
    node(8, "Stream/Input/Audio", "output").monitor = true;
    link(10, 1, 5);
    link(11, 1, 5); // stereo
    link(12, 1, 6);
    link(13, 2, 7);
    link(14, 3, 7);
    link(15, 4, 6);
    link(16, 1, 8);
    const auto rows = graph.captures(0);
    assert(rows.size() == 4);
    assert(rows[0].toMap()["kind"] == "mic");
    assert(rows[1].toMap()["app"] == "meeting");
    assert(rows[2].toMap()["kind"] == "camera");
    assert(rows[3].toMap()["kind"] == "screen");
    graph.objects[5].active = false;
    assert(graph.captures(0).size() == 3);
    mic.muted = true;
    assert(graph.captures(0)[0].toMap()["muted"].toBool());
    // A previously queued mute must not touch a replacement node at the same id.
    mic.muted = false;
    mic.token = 100;
    assert(graph.captures(1)[0].toMap()["token"] == "100");
    graph.objects.erase(1);
    assert(graph.captures(0).size() == 2);
    graph.objects[13].active = false;
    graph.objects.erase(14);
    assert(graph.captures(0).isEmpty());
    graph.sinks.insert(30);
    assert(!graph.sinkOnly(32));
    node(32, "Stream/Input/Audio", "dynais.spectrum").monitor = true;
    link(33, 30, 32);
    link(34, 30, 32);
    assert(graph.sinkOnly(32));
    assert(graph.captures(0).isEmpty());
    link(35, 9, 32); // non-sink or unresolved peer
    assert(!graph.sinkOnly(32));
    graph.objects[35].active = false;
    assert(graph.sinkOnly(32));
    graph.sinks.clear();
    assert(!graph.sinkOnly(32));
    dynais::capture::Graph restarted;
    assert(restarted.captures(0).isEmpty());
}
