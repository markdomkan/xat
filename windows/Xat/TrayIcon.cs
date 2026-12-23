using System;
using System.Runtime.InteropServices;
using Microsoft.UI.Xaml;
using uniffi.xat_core;
using Xat.ViewModels;

namespace Xat;

/// The icon next to the clock. WinUI has none, so it talks to Win32 and listens to the messages of the window.
sealed class TrayIcon : IDisposable
{
    const uint CallbackMessage = 0x8001; // WM_APP + 1
    const uint QuitCommand = 1;

    readonly nint window;
    readonly Action open;
    readonly Action quit;
    readonly Action sessionEnding;
    readonly SubclassProc proc; // Kept in a field, or the garbage collector frees it while Windows still calls it.
    readonly uint taskbarCreated = RegisterWindowMessage("TaskbarCreated");
    NotifyIconData data;

    public TrayIcon(Window owner, string iconPath, Action open, Action quit, Action sessionEnding)
    {
        window = WinRT.Interop.WindowNative.GetWindowHandle(owner);
        this.open = open;
        this.quit = quit;
        this.sessionEnding = sessionEnding;
        var dpi = GetDpiForWindow(window);
        data = new NotifyIconData
        {
            Size = (uint)Marshal.SizeOf<NotifyIconData>(),
            Window = window,
            Flags = 0x1 | 0x2 | 0x4 | 0x80, // Message, icon, tip, and show the tip.
            CallbackMessage = CallbackMessage,
            Icon = LoadImage(0, iconPath, 1, GetSystemMetricsForDpi(49, dpi), GetSystemMetricsForDpi(50, dpi), 0x10),
            Tip = "Xat",
            Info = "",
            InfoTitle = "",
            Version = 4,
        };
        proc = OnMessage;
        SetWindowSubclass(window, proc, 1, 0);
        Add();
    }

    /// False if Windows did not take the icon: then closing the window must not hide it, or there is no way back.
    public bool IsShown { get; private set; }

    void Add()
    {
        IsShown = Shell_NotifyIcon(0, ref data); // NIM_ADD
        if (IsShown) Shell_NotifyIcon(4, ref data); // NIM_SETVERSION
    }

    public void Dispose()
    {
        if (data.Icon == 0) return;
        Shell_NotifyIcon(2, ref data); // NIM_DELETE
        IsShown = false;
        RemoveWindowSubclass(window, proc, 1);
        DestroyIcon(data.Icon);
        data.Icon = 0;
    }

    nint OnMessage(nint hwnd, uint message, nint wParam, nint lParam, nuint id, nuint refData)
    {
        if (message == CallbackMessage)
        {
            switch ((uint)(lParam & 0xFFFF))
            {
                case 0x400 or 0x401: open(); break; // Click, or Enter on the keyboard.
                // The position comes in wParam, signed: a screen can be left of or above the main one.
                case 0x7B: ShowMenu((short)(wParam & 0xFFFF), (short)((wParam >> 16) & 0xFFFF)); break;
            }
            return 0;
        }
        // Explorer restarted and forgot the icons.
        if (message == taskbarCreated) Add();
        // WM_ENDSESSION: Windows is shutting down or signing out, and the window never closes.
        if (message == 0x16 && wParam != 0) sessionEnding();
        return DefSubclassProc(hwnd, message, wParam, lParam);
    }

    void ShowMenu(int x, int y)
    {
        var menu = CreatePopupMenu();
        AppendMenu(menu, 0, QuitCommand, Texts.T(TextKey.QuitXat));
        // Without this the menu stays open when the user clicks outside it.
        SetForegroundWindow(window);
        var command = TrackPopupMenuEx(menu, 0x100 | 0x2, x, y, window, 0); // Return the command, right button too.
        DestroyMenu(menu);
        if (command == QuitCommand) quit();
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct NotifyIconData
    {
        public uint Size;
        public nint Window;
        public uint Id;
        public uint Flags;
        public uint CallbackMessage;
        public nint Icon;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Tip;
        public uint State;
        public uint StateMask;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 256)] public string Info;
        public uint Version;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)] public string InfoTitle;
        public uint InfoFlags;
        public Guid Item;
        public nint BalloonIcon;
    }

    delegate nint SubclassProc(nint window, uint message, nint wParam, nint lParam, nuint id, nuint refData);

    [DllImport("shell32.dll", EntryPoint = "Shell_NotifyIconW")]
    static extern bool Shell_NotifyIcon(uint message, ref NotifyIconData data);

    [DllImport("comctl32.dll")]
    static extern bool SetWindowSubclass(nint window, SubclassProc proc, nuint id, nuint refData);

    [DllImport("comctl32.dll")]
    static extern bool RemoveWindowSubclass(nint window, SubclassProc proc, nuint id);

    [DllImport("comctl32.dll")]
    static extern nint DefSubclassProc(nint window, uint message, nint wParam, nint lParam);

    [DllImport("user32.dll", EntryPoint = "RegisterWindowMessageW", CharSet = CharSet.Unicode)]
    static extern uint RegisterWindowMessage(string name);

    [DllImport("user32.dll", EntryPoint = "LoadImageW", CharSet = CharSet.Unicode)]
    static extern nint LoadImage(nint instance, string name, uint type, int width, int height, uint flags);

    [DllImport("user32.dll")]
    static extern bool DestroyIcon(nint icon);

    [DllImport("user32.dll")]
    static extern uint GetDpiForWindow(nint window);

    [DllImport("user32.dll")]
    static extern int GetSystemMetricsForDpi(int index, uint dpi);

    [DllImport("user32.dll")]
    static extern nint CreatePopupMenu();

    [DllImport("user32.dll", EntryPoint = "AppendMenuW", CharSet = CharSet.Unicode)]
    static extern bool AppendMenu(nint menu, uint flags, nuint id, string text);

    [DllImport("user32.dll")]
    static extern uint TrackPopupMenuEx(nint menu, uint flags, int x, int y, nint window, nint parameters);

    [DllImport("user32.dll")]
    static extern bool DestroyMenu(nint menu);

    [DllImport("user32.dll")]
    static extern bool SetForegroundWindow(nint window);
}
