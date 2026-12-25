using System;
using System.Collections.Generic;
using System.Linq;
using CommunityToolkit.Mvvm.ComponentModel;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>The language of the app. It changes when Xat starts again.</summary>
public sealed partial class LanguageViewModel : ObservableObject
{
    static readonly (string? Code, TextKey Name)[] Choices =
    [
        (null, TextKey.SystemLanguage),
        ("ca", TextKey.CatalanName),
        ("es", TextKey.SpanishName),
        ("en", TextKey.EnglishName),
    ];

    readonly ILanguageStore _store;
    readonly int _atLaunch;

    public LanguageViewModel(ILanguageStore store)
    {
        _store = store;
        var saved = store.Read();
        _atLaunch = Math.Max(0, Array.FindIndex(Choices, choice => choice.Code == saved));
        SelectedIndex = _atLaunch;
    }

    public IReadOnlyList<string> Names { get; } = [.. Choices.Select(choice => Texts.T(choice.Name))];

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(NeedsRestart))]
    public partial int SelectedIndex { get; set; }

    /// <summary>The app is still in the language it started with.</summary>
    public bool NeedsRestart => SelectedIndex != _atLaunch;

    partial void OnSelectedIndexChanged(int value)
    {
        // A list without a selection says -1.
        if (value >= 0) _store.Write(Choices[value].Code);
    }
}
