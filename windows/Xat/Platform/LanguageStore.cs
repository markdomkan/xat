using Microsoft.Win32;
using Xat.ViewModels;

namespace Xat.Platform;

/// <summary>Keeps the chosen language in the registry of the user.</summary>
public sealed class LanguageStore : ILanguageStore
{
    const string Key = @"Software\Xat";
    const string Value = "Language";

    public string? Read()
    {
        using var key = Registry.CurrentUser.OpenSubKey(Key);
        return key?.GetValue(Value) as string;
    }

    public void Write(string? code)
    {
        using var key = Registry.CurrentUser.CreateSubKey(Key);
        if (code is null) key.DeleteValue(Value, throwOnMissingValue: false);
        else key.SetValue(Value, code);
    }
}
