// Linked only by the Rust display integration test.
#include "../../bridge_lifetime.h"

extern "C" bool qt_display_test_session(bool (*check)()) noexcept try {
    if (!check || QCoreApplication::instance()) return false;
    int argc = 1;
    char name[] = "dynais-display-test";
    char *argv[] = {name, nullptr};
    QCoreApplication app(argc, argv);
    dynais::Lifetime lifetime;
    return check();
} catch (...) { return false; }
