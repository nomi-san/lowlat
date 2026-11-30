// A KWin plugin that says whether an application has locked the pointer.
//
// **The session's signal for relative pointer mode** (docs/07-platforms.md
// section 2.1). Below the session the host sees only the pointer plane, which
// says whether a pointer is drawn and not whether an application took the
// pointer; KWin knows the second and keeps it to itself. This publishes it on
// the session bus as one property, `Locked` on `org.lowlat.Pointer` at
// `/LowlatPointer` under KWin's own name, with a signal on change. The session
// helper reads it and tells the host.
//
// **Locked, not confined.** A confined pointer still moves absolutely inside
// its region, which a guest's absolute input serves; only a locked one wants
// deltas.

#include "plugin.h"
#include "wayland/pointerconstraints_v1.h"
#include "wayland/seat.h"
#include "wayland/surface.h"
#include "wayland_server.h"

#include <QDBusConnection>
#include <QTimer>

namespace KWin
{

class LowlatPointer : public Plugin
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.lowlat.Pointer")
    Q_PROPERTY(bool Locked READ locked NOTIFY LockedChanged)

public:
    LowlatPointer()
    {
        QDBusConnection::sessionBus().registerObject(QStringLiteral("/LowlatPointer"),
                                                     this,
                                                     QDBusConnection::ExportAllProperties | QDBusConnection::ExportAllSignals);
        // **Asked on a cadence rather than followed by signal.** A lock is
        // made, activated and dropped through three objects whose lifetimes
        // differ, and a twentieth of a second is below what a guest notices
        // when a game takes the pointer.
        connect(&m_timer, &QTimer::timeout, this, &LowlatPointer::poll);
        m_timer.start(50);
    }

    ~LowlatPointer() override
    {
        QDBusConnection::sessionBus().unregisterObject(QStringLiteral("/LowlatPointer"));
    }

    bool locked() const
    {
        return m_locked;
    }

Q_SIGNALS:
    void LockedChanged(bool locked);

private:
    void poll()
    {
        bool now = false;
        if (WaylandServer *server = waylandServer()) {
            if (SeatInterface *seat = server->seat()) {
                if (SurfaceInterface *surface = seat->focusedPointerSurface()) {
                    if (LockedPointerV1Interface *lock = surface->lockedPointer()) {
                        now = lock->isLocked();
                    }
                }
            }
        }
        if (now != m_locked) {
            m_locked = now;
            Q_EMIT LockedChanged(now);
        }
    }

    QTimer m_timer;
    bool m_locked = false;
};

class LowlatPointerFactory : public PluginFactory
{
    Q_OBJECT
    Q_PLUGIN_METADATA(IID PluginFactory_iid FILE "metadata.json")
    Q_INTERFACES(KWin::PluginFactory)

public:
    std::unique_ptr<Plugin> create() const override
    {
        return std::make_unique<LowlatPointer>();
    }
};

} // namespace KWin

#include "main.moc"
