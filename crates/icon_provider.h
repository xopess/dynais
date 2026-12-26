#pragma once
#include <QBuffer>
#include <QImageReader>
#include <QQuickImageProvider>

namespace dynais {
// The icon components generate small, square SVGs locally. Qt Quick's data:
// MIME lookup loads unrelated image plugins, even before the first frame.
// Decode only SVG, on the image worker, at the size requested by Quick.
class IconProvider final : public QQuickImageProvider {
public:
    IconProvider() : QQuickImageProvider(Image, ForceAsynchronousImageLoading) {}

    QImage requestImage(const QString &id, QSize *size, const QSize &requested) override {
        if (id.size() > 8192 || requested.width() > 1024 || requested.height() > 1024)
            return {};
        QBuffer input;
        input.setData(QByteArray::fromPercentEncoding(id.toUtf8()));
        if (!input.open(QIODevice::ReadOnly) || !input.data().startsWith("<svg "))
            return {};
        QImageReader reader(&input, "svg");
        reader.setAutoDetectImageFormat(false);
        reader.setScaledSize(requested.isEmpty() ? QSize(24, 24) : requested);
        QImage image = reader.read();
        if (size) *size = image.size();
        return image;
    }
};
} // namespace dynais
