using CommunityToolkit.Mvvm.ComponentModel;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>A field of the form to log in, with what the user writes in it.</summary>
public sealed partial class LoginFieldRow(LoginField asked) : ObservableObject
{
    public string Label => asked.Label;
    public bool IsSecret => asked.IsSecret;
    public bool IsVisible => !IsSecret;

    [ObservableProperty]
    public partial string Answer { get; set; } = "";

    public bool Shows(LoginField other) => other == asked;
}
