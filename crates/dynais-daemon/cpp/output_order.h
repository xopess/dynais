#pragma once

#include <QtWaylandClient/QWaylandClientExtension>
#include <QStringList>
#include <functional>
#include "output-order-client.h"

class OutputOrder final : public QWaylandClientExtension {
public:
    OutputOrder(QObject *parent, std::function<void(const QString &)> changed)
        : QWaylandClientExtension(1), m_changed(std::move(changed)) {
        setParent(parent);
        connect(this, &QWaylandClientExtension::activeChanged, this, [this] {
            if (!isActive()) {
                clear();
                m_changed({});
            }
        });
    }
    ~OutputOrder() override { clear(); }

    const wl_interface *extensionInterface() const override { return &kde_output_order_v1_interface; }
    void bind(wl_registry *registry, int id, int) override {
        m_order = static_cast<kde_output_order_v1 *>(wl_registry_bind(registry, id, extensionInterface(), 1));
        static const kde_output_order_v1_listener listener = {
            [](void *data, kde_output_order_v1 *, const char *name) {
                static_cast<OutputOrder *>(data)->m_batch.append(QString::fromUtf8(name));
            },
            [](void *data, kde_output_order_v1 *) {
                auto *self = static_cast<OutputOrder *>(data);
                const QString primary = self->m_batch.value(0);
                self->m_batch.clear();
                self->m_changed(primary);
            }
        };
        kde_output_order_v1_add_listener(m_order, &listener, this);
    }
private:
    void clear() {
        if (m_order) kde_output_order_v1_destroy(m_order);
        m_order = nullptr;
        m_batch.clear();
    }
    kde_output_order_v1 *m_order = nullptr;
    QStringList m_batch;
    std::function<void(const QString &)> m_changed;
};
