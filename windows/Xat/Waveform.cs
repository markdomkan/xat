using System;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using Windows.Foundation;

namespace Xat;

/// The bars of an audio message: solid up to what has been played. Click or drag to seek.
public sealed partial class Waveform : Canvas
{
    const double Gap = 2, ThinnestBar = 1.5, ShortestBar = 3, NotPlayed = 0.35;

    double[] levels = [];
    double progress;
    Brush? tint;
    double? dragging;

    /// Where the user wants to listen from, from 0 to 1.
    public event TypedEventHandler<Waveform, double>? Seek;

    public Waveform()
    {
        // Without a background the gaps between the bars don't get the clicks.
        Background = Ui.Transparent;
        SizeChanged += (_, _) => PlaceBars();
        PointerPressed += OnPointerPressed;
        PointerMoved += OnPointerMoved;
        PointerReleased += OnPointerReleased;
        // The system took the pointer, for example to scroll with a finger: don't seek.
        PointerCaptureLost += (_, _) => Drag(null);
    }

    /// Height of each bar, from 0 to 1.
    public double[] Levels
    {
        get => levels;
        set
        {
            levels = value;
            while (Children.Count > levels.Length) Children.RemoveAt(Children.Count - 1);
            while (Children.Count < levels.Length) Children.Add(new Rectangle { Fill = tint });
            PlaceBars();
            ShowProgress();
        }
    }

    /// How much has been played, from 0 to 1.
    public double Progress
    {
        get => progress;
        set
        {
            progress = value;
            ShowProgress();
        }
    }

    public Brush? Tint
    {
        get => tint;
        set
        {
            tint = value;
            foreach (var child in Children) ((Rectangle)child).Fill = tint;
        }
    }

    void PlaceBars()
    {
        if (levels.Length == 0 || ActualWidth == 0) return;
        var width = Math.Max((ActualWidth - (levels.Length - 1) * Gap) / levels.Length, ThinnestBar);
        for (var i = 0; i < levels.Length; i++)
        {
            var bar = (Rectangle)Children[i];
            bar.Width = width;
            bar.Height = Math.Max(ActualHeight * levels[i], ShortestBar);
            bar.RadiusX = bar.RadiusY = width / 2;
            SetLeft(bar, i * (width + Gap));
            SetTop(bar, (ActualHeight - bar.Height) / 2);
        }
    }

    void ShowProgress()
    {
        var shown = dragging ?? progress;
        for (var i = 0; i < Children.Count; i++) Children[i].Opacity = (i + 0.5) / Children.Count <= shown ? 1 : NotPlayed;
    }

    void Drag(double? to)
    {
        dragging = to;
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
        if (dragging != null) Drag(FractionAt(e));
    }

    void OnPointerReleased(object sender, PointerRoutedEventArgs e)
    {
        if (dragging == null) return;
        var to = FractionAt(e);
        Drag(null);
        ReleasePointerCapture(e.Pointer);
        Seek?.Invoke(this, to);
        e.Handled = true;
    }
}
