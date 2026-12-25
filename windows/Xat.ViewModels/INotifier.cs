using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>Shows messages outside the window of Xat.</summary>
public interface INotifier
{
    void Remove(string chat);
    void Show(NotificationItem item);
}
