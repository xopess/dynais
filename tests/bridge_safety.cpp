#include "../crates/bridge_lifetime.h"
#include <cassert>
#include <future>

int main() {
    assert(!dynais::copyBytes(nullptr, 1));
    assert(!dynais::copyBytes("a", SIZE_MAX));
    assert(!dynais::copyBytes("aa", 2, 1));
    assert(dynais::copyBytes(nullptr, 0)->isEmpty());
    assert(*dynais::copyBytes("abc", 3) == "abc");
    assert(!dynais::Lease{}.valid);
    std::thread worker;
    std::promise<void> started;
    {
        dynais::Lifetime live;
        worker = std::thread([&] {
            dynais::Lease lease;
            assert(lease.valid);
            started.set_value();
            // Retirement prevents new work while waiting for existing calls.
            while (dynais::Lease{}.valid) std::this_thread::yield();
        });
        started.get_future().wait();
    }
    worker.join();
    assert(!dynais::Lease{}.valid);
}
