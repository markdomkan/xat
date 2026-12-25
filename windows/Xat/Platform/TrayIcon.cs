using System;
using System.Runtime.InteropServices;
using Microsoft.UI.Xaml;
using uniffi.xat_core;
using Xat.ViewModels;
using static Xat.Platform.Win32;

namespace Xat.Platform;

/// <summary>The icon next to the clock. WinUI has none, so it talks to Win32 and listens to the messages of the window.</summary>
sealed class TrayIcon
{
    const uint CallbackMessage = WM_APP + 1;
    const nuint SubclassId = 1;
    const uint QuitCommand = 1;

    readonly nint _window;
    readonly SubclassProc _proc; // Kept in a field, or the garbage collector frees it while Windows still calls it.
    readonly uint _taskbarCreated = RegisterWindowMessage("TaskbarCreated");
    NotifyIconData _data;

    public TrayIcon(Window owner, string iconPath)
    {
        _window = WinRT.Interop.WindowNative.GetWindowHandle(owner);
        _data = new NotifyIconData
        {
            Size = (uint)Marshal.SizeOf<NotifyIconData>(),
            Window = _window,
            Flags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
            CallbackMessage = CallbackMessage,
            Icon = LoadSmallIcon(iconPath, GetDpiForWindow(_window)),
            Tip = "Xat",
            Info = "",
            InfoTitle = "",
            Version = NOTIFYICON_VERSION_4,
        };
        _proc = (window, message, wParam, lParam, _, _) =>
            Handle(message, wParam, lParam) ? 0 : DefSubclassProc(window, message, wParam, lParam);
        SetWindowSubclass(_window, _proc, SubclassId, 0);
        Add();
    }

    /// <summary>The user clicked the icon.</summary>
    public event Action? Opened;
    /// <summary>The user chose to quit in its menu.</summary>
    public event Action? QuitRequested;
    /// <summary>Windows is shutting down or signing out: the window never closes.</summary>
    public event Action? SessionEnding;

    /// <summary>False if Windows did not take the icon: then closing the window must not hide it, or there is no way back.</summary>
    public bool IsShown { get; private set; }

    static nint LoadSmallIcon(string path, uint dpi) => LoadImage(
        0, path, IMAGE_ICON, GetSystemMetricsForDpi(SM_CXSMICON, dpi), GetSystemMetricsForDpi(SM_CYSMICON, dpi), LR_LOADFROMFILE);

    void Add()
    {
        IsShown = Shell_NotifyIcon(NIM_ADD, ref _data);
        if (IsShown) Shell_NotifyIcon(NIM_SETVERSION, ref _data);
    }

    /// <summary>Takes the icon away, and stops listening to the window.</summary>
    public void Remove()
    {
        if (_data.Icon == 0) return;
        Shell_NotifyIcon(NIM_DELETE, ref _data);
        IsShown = false;
        RemoveWindowSubclass(_window, _proc, SubclassId);
        DestroyIcon(_data.Icon);
        _data.Icon = 0;
    }

    /// <summary>Returns whether the message was for the icon, and nobody else has to see it.</summary>
    bool Handle(uint message, nint wParam, nint lParam)
    {
        if (message == CallbackMessage)
        {
            OnIconEvent(LowWord(lParam), wParam);
            return true;
        }
        // Explorer restarted and forgot the icons.
        if (message == _taskbarCreated) Add();
        if (message == WM_ENDSESSION && wParam != 0) SessionEnding?.Invoke();
        return false;
    }

    void OnIconEvent(uint action, nint position)
    {
        if (action is NIN_SELECT or NIN_KEYSELECT) Opened?.Invoke();
        // The position is signed: a screen can be left of or above the main one.
        else if (action == WM_CONTEXTMENU) ShowMenu((short)LowWord(position), (short)LowWord(position >> 16));
    }

    static ushort LowWord(nint value) => (ushort)(value & 0xFFFF);

    void ShowMenu(int x, int y)
    {
        var menu = CreatePopupMenu();
        AppendMenu(menu, 0, QuitCommand, Texts.T(TextKey.QuitXat));
        // Without this the menu stays open when the user clicks outside it.
        SetForegroundWindow(_window);
        var command = TrackPopupMenuEx(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, x, y, _window, 0);
        DestroyMenu(menu);
        if (command == QuitCommand) QuitRequested?.Invoke();
    }
}
