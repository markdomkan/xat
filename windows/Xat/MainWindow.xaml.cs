using System;
using System.IO;
using System.Linq;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.Windows.AppLifecycle;
using uniffi.xat_core;
using Windows.ApplicationModel.DataTransfer;
using Windows.Graphics;
using Windows.Storage;
using Xat.Platform;
using Xat.Rows;
using Xat.ViewModels;

namespace Xat;

/// <summary>The window: it puts the views together, and connects them with the core and with Windows.</summary>
public sealed partial class MainWindow : Window
{
    static readonly SizeInt32 StartSize = new(1200, 800);
    static readonly string IconPath = Path.Combine(AppContext.BaseDirectory, "Xat.ico");

    readonly Updates _updates = new();
    readonly Notifier _notifier = new();
    readonly TrayIcon _tray;
    bool _isQuitting;

    public MainWindow()
    {
        var listener = new ChangeListener(DispatcherQueue);
        Model = new MainViewModel(new Core(listener), new StyledRows(), _notifier, _updates, DefaultApp.Open);
        InitializeComponent();
        Chooser.Model = Model.Accounts;
        Pairing.Model = Model.Accounts.Linking;
        Settings.Model = Model;
        Settings.Languages = new LanguageViewModel(new LanguageStore());
        Settings.LanguageRestartRequested += Restart;
        News.Model = Model;
        ChatSidebar.Model = Model;
        Conversation.Model = Model;
        SetUpFrame();

        _tray = new TrayIcon(this, IconPath);
        ForegroundMonitor.Watch(this, Model.SetForeground);
        ConnectTray();
        ConnectNotifications();
        ConnectUpdates();
        listener.Refresh = Model.Refresh;
        // Whatever changed before connecting.
        Model.Refresh();
    }

    public MainViewModel Model { get; }

    void SetUpFrame()
    {
        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppTitleBar);
        SystemBackdrop = new MicaBackdrop();
        AppWindow.SetIcon(IconPath);
        AppWindow.Resize(StartSize);
        AppWindow.Closing += OnClosing;
        Closed += OnClosed;
    }

    void ConnectTray()
    {
        _tray.Opened += BringToFront;
        _tray.QuitRequested += Quit;
        _tray.SessionEnding += Model.Save;
    }

    void ConnectNotifications()
    {
        _notifier.Opened += chat => DispatcherQueue.TryEnqueue(() =>
        {
            BringToFront();
            Model.Select(chat);
        });
        _notifier.Start();
    }

    void ConnectUpdates()
    {
        ChatSidebar.RestartRequested += RestartToUpdate;
        Settings.RestartRequested += RestartToUpdate;
        _updates.Ready += version => DispatcherQueue.TryEnqueue(() => Model.Updates.ShowReady(version));
        _updates.Start();
    }

    /// <summary>Shows the window wherever it is: hidden, minimized or behind others.</summary>
    public void BringToFront()
    {
        AppWindow.Show();
        if (AppWindow.Presenter is OverlappedPresenter { State: OverlappedPresenterState.Minimized } window) window.Restore();
        Activate();
        Win32.SetForegroundWindow(WinRT.Interop.WindowNative.GetWindowHandle(this));
    }

    /// <summary>Closing the window only hides it: Xat stays connected until the user quits from the tray icon.</summary>
    void OnClosing(AppWindow sender, AppWindowClosingEventArgs args)
    {
        if (_isQuitting || !_tray.IsShown) return;
        args.Cancel = true;
        AppWindow.Hide();
    }

    void OnClosed(object sender, WindowEventArgs args)
    {
        _tray.Remove();
        _notifier.Stop();
        Model.Save();
    }

    void Quit()
    {
        _isQuitting = true;
        Close();
    }

    void RestartToUpdate()
    {
        Model.Save();
        _tray.Remove();
        _updates.Restart();
    }

    /// <summary>Starts Xat again, for a new language.</summary>
    void Restart()
    {
        Model.Save();
        _tray.Remove();
        _notifier.Stop();
        AppInstance.Restart("");
    }

    void OnReplyShortcut(KeyboardAccelerator sender, KeyboardAcceleratorInvokedEventArgs args)
    {
        args.Handled = true;
        Model.Conversation.ReplyToLast();
    }

    // Dropping files

    bool TakesDrop(DragEventArgs e) =>
        Model.HasSelection && Model.IsChatVisible && Model.Composer.CanAttach && e.DataView.Contains(StandardDataFormats.StorageItems);

    void OnDragOver(object sender, DragEventArgs e)
    {
        if (!TakesDrop(e)) return;
        e.AcceptedOperation = DataPackageOperation.Copy;
        e.DragUIOverride.Caption = Texts.T(TextKey.Attach);
        DropHint.Visibility = Visibility.Visible;
    }

    void OnDragLeave(object sender, DragEventArgs e) => DropHint.Visibility = Visibility.Collapsed;

    async void OnDrop(object sender, DragEventArgs e)
    {
        DropHint.Visibility = Visibility.Collapsed;
        if (!TakesDrop(e)) return;
        var items = await e.DataView.GetStorageItemsAsync();
        Model.Composer.Attach(items.OfType<StorageFile>().Select(f => f.Path));
    }
}
