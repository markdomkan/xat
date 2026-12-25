using System;
using System.ComponentModel;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml.Controls;
using uniffi.xat_core;
using Xat.ViewModels;

namespace Xat.Views;

/// <summary>How to link Xat with the phone, and the code to scan with it.</summary>
public sealed partial class PairingView : UserControl
{
    static readonly TimeSpan ClockInterval = TimeSpan.FromSeconds(1);

    readonly DispatcherQueueTimer _clock; // Kept in a field, or it stops.
    string? _shownCode;

    public PairingView()
    {
        InitializeComponent();
        _clock = DispatcherQueue.CreateTimer();
        _clock.Interval = ClockInterval;
        _clock.Tick += (_, _) => Model.UpdateQrCountdown(DateTimeOffset.UtcNow);
    }

    /// <summary>The window sets it before the view loads.</summary>
    public AccountViewModel Model
    {
        get;
        set
        {
            field = value;
            value.PropertyChanged += OnAccountChanged;
            _clock.Start();
        }
    } = null!;

    async void OnAccountChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName != nameof(Model.Status) || Model.Status is not CoreStatus.Qr { Code: var code } || code == _shownCode) return;
        _shownCode = code;
        var image = await QrCode.Draw(code);
        // Another code may have arrived meanwhile.
        if (_shownCode == code) QrImage.Source = image;
    }
}
