#pragma once
#include <memory>
#include <cstdint>
class LiveDesktop;
class PrivacyMonitor {
    struct Worker;
    std::unique_ptr<Worker> worker;

  public:
    explicit PrivacyMonitor(LiveDesktop *);
    ~PrivacyMonitor();
    void mute(uint64_t token);
    void spectrum(uint64_t);
};
