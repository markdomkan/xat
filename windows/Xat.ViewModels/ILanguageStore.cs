namespace Xat.ViewModels;

/// <summary>Keeps the language the user chose, for the next start.</summary>
public interface ILanguageStore
{
    /// <summary>The code of the language, or null to follow the system.</summary>
    string? Read();
    void Write(string? code);
}
