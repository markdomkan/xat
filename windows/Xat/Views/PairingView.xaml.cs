using System;
using System.ComponentModel;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml.Controls;
using Xat.ViewModels;

namespace Xat.Views;

/// <summary>What to do to link an account, and what its channel asks for.</summary>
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
        _clock.Tick += (_, _) => Model.UpdateCountdown(DateTimeOffset.UtcNow);
    }

    /// <summary>The window sets it before the view loads.</summary>
    public LinkingViewModel Model
    {
        get;
        set
        {
            field = value;
            value.PropertyChanged += OnLinkingChanged;
            Form.Model = value.Form;
            _clock.Start();
        }
    } = null!;

    /// <summary>What to do goes beside what the channel asks for; a title alone, above it.</summary>
    static Orientation Direction(bool hasSteps) => hasSteps ? Orientation.Horizontal : Orientation.Vertical;

    async void OnLinkingChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName != nameof(Model.Code) || Model.Code is not { } code || code == _shownCode) return;
        _shownCode = code;
        var image = await QrCode.Draw(code);
        // Another code may have arrived meanwhile.
        if (_shownCode == code) QrImage.Source = image;
    }
}
