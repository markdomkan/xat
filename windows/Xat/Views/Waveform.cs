using System;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using Windows.Foundation;

namespace Xat.Views;

/// <summary>The bars of an audio message: solid up to what has been played. Click or drag to seek.</summary>
public sealed partial class Waveform : Canvas
{
    const double Gap = 2, ThinnestBar = 1.5, ShortestBar = 3, NotPlayed = 0.35;

    double? _dragging;

    /// <summary>Where the user wants to listen from, from 0 to 1.</summary>
    public event TypedEventHandler<Waveform, double>? Seek;

    public Waveform()
    {
        // Without a background the gaps between the bars don't get the clicks.
        Background = Theme.Transparent;
        SizeChanged += (_, _) => PlaceBars();
        PointerPressed += OnPointerPressed;
        PointerMoved += OnPointerMoved;
        PointerReleased += OnPointerReleased;
        // The system took the pointer, for example to scroll with a finger: don't seek.
        PointerCaptureLost += (_, _) => Drag(null);
    }

    /// <summary>Height of each bar, from 0 to 1.</summary>
    public double[] Levels
    {
        get;
        set
        {
            field = value;
            while (Children.Count > Levels.Length) Children.RemoveAt(Children.Count - 1);
            while (Children.Count < Levels.Length) Children.Add(new Rectangle { Fill = Tint });
            PlaceBars();
            ShowProgress();
        }
    } = [];

    /// <summary>How much has been played, from 0 to 1.</summary>
    public double Progress
    {
        get;
        set
        {
            field = value;
            ShowProgress();
        }
    }

    public Brush? Tint
    {
        get;
        set
        {
            field = value;
            foreach (var child in Children) ((Rectangle)child).Fill = Tint;
        }
    }

    void PlaceBars()
    {
        if (Levels.Length == 0 || ActualWidth == 0) return;
        var width = Math.Max((ActualWidth - (Levels.Length - 1) * Gap) / Levels.Length, ThinnestBar);
        for (var i = 0; i < Levels.Length; i++)
        {
            var bar = (Rectangle)Children[i];
            bar.Width = width;
            bar.Height = Math.Max(ActualHeight * Levels[i], ShortestBar);
            bar.RadiusX = bar.RadiusY = width / 2;
            SetLeft(bar, i * (width + Gap));
            SetTop(bar, (ActualHeight - bar.Height) / 2);
        }
    }

    void ShowProgress()
    {
        var shown = _dragging ?? Progress;
        for (var i = 0; i < Children.Count; i++) Children[i].Opacity = (i + 0.5) / Children.Count <= shown ? 1 : NotPlayed;
    }

    void Drag(double? to)
    {
        _dragging = to;
        ShowProgress();
    }

    double FractionAt(PointerRoutedEventArgs e) => Math.Clamp(e.GetCurrentPoint(this).Position.X / ActualWidth, 0, 1);

    void OnPointerPressed(object sender, PointerRoutedEventArgs e)
    {
        // The right button opens the menu of the message.
        if (!e.GetCurrentPoint(this).Properties.IsLeftButtonPressed || !CapturePointer(e.Pointer)) return;
        Drag(FractionAt(e));
        e.Handled = true;
    }

    void OnPointerMoved(object sender, PointerRoutedEventArgs e)
    {
        if (_dragging != null) Drag(FractionAt(e));
    }

    void OnPointerReleased(object sender, PointerRoutedEventArgs e)
    {
        if (_dragging == null) return;
        var to = FractionAt(e);
        Drag(null);
        ReleasePointerCapture(e.Pointer);
        Seek?.Invoke(this, to);
        e.Handled = true;
    }
}
