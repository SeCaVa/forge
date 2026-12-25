// Las palabras del mundo: cambia en los textos del juego (`_("…")`, `COMPOUND_STRING("…")` y `.string "…"`) las que
// dice `forge/palabras.txt`, y nada más. Una por línea: la del juego, un tabulador y la de este proyecto. Sin ese
// archivo, el texto sale como entró. Un espacio vale también por un cambio de línea, y ninguna línea se mueve de sitio.
// Tras otro tabulador puede decir con cuáles va: `2>3` está sólo donde deja el que pone 2 y deja un 3 a lo que siga; con
// `!`, sólo cambia si lo que sigue va con ella: «el» delante de «Mochila», y delante de nada más. El número de detrás es
// lo lejos que puede estar de ella, de 1 a 3: «todo el Gimnasio», pero no «el del Gimnasio».
// La que trae sus propios cambios de línea es un cuadro de diálogo entero, partido de otra manera: sólo vale si lo es.
#include <map>
#include <vector>

namespace forge
{

// Un trozo de un texto: una letra, un espacio, una orden (`\n`), algo entre llaves o la costura entre dos comillas.
struct Piece
{
    enum Kind { Letter, Other, Space, Break, Braces, Seam } kind;
    std::string text;
};
typedef std::vector<Piece> Pieces;

struct Word
{
    // Sin nadie delante con mayúscula: «Ball», pero no «Shadow Ball».
    bool alone;
    // Como está en la lista y, desde la primera vez que hace falta, en trozos: casi ningún archivo las dice todas.
    std::string line;
    std::vector<Pieces> from;
    std::string to;
    // Un cuadro de diálogo entero, con sus propios cambios de línea.
    bool page;
    int needs;
    int sets;
    int tied;
};

// Sitios que hay junto a cada palabra: con una detrás, con varias, después de ella y después de lo que se dice de ella;
// y estos dos otra vez, si son varias.
static const int PLACES = 6;
// Lo que sigue se dice de lo que había delante, si es otra de las palabras: «el entrenador del Gimnasio está cansado».
static const int BACK = 255;

static bool IsLetter(const std::string& c)
{
    unsigned char a = c[0], b = c.length() > 1 ? c[1] : 0;
    return (a >= 'a' && a <= 'z') || (a >= 'A' && a <= 'Z') || (a == 0xC3 && b != 0x97 && b != 0xB7);
}

static bool IsCapital(const std::string& c)
{
    unsigned char a = c[0], b = c.length() > 1 ? c[1] : 0;
    return (a >= 'A' && a <= 'Z') || (a == 0xC3 && b >= 0x80 && b < 0x9F && b != 0x97);
}

// Cuántos bytes ocupa la letra que hay en un sitio.
static std::size_t LetterAt(const char *s, std::size_t at, std::size_t end)
{
    unsigned char c = s[at];
    std::size_t length = c < 0x80 ? 1 : c < 0xE0 ? 2 : c < 0xF0 ? 3 : 4;
    return at + length > end ? end - at : length;
}

// Dónde sigue el texto después de unas comillas que se cierran, si sigue: el largo de la costura.
static std::size_t SeamAt(const char *s, std::size_t at, std::size_t end, bool isAsm)
{
    std::size_t i = at + 1;
    while (i < end && (s[i] == ' ' || s[i] == '\t' || s[i] == '\r' || s[i] == '\n'))
        i++;
    if (isAsm)
    {
        if (i + 7 >= end || std::strncmp(s + i, ".string", 7) != 0)
            return 0;
        for (i += 7; i < end && (s[i] == ' ' || s[i] == '\t'); i++)
            ;
    }
    return i < end && s[i] == '"' ? i + 1 - at : 0;
}

// Lee un texto, que empieza después de sus comillas, hasta las últimas. Devuelve dónde están.
static std::size_t Cut(const char *s, std::size_t at, std::size_t end, bool isAsm, Pieces& out)
{
    while (at < end)
    {
        std::size_t length = 1;
        Piece::Kind kind = Piece::Other;
        unsigned char c = s[at];
        if (c == '"')
        {
            length = SeamAt(s, at, end, isAsm);
            if (length == 0)
                return at;
            kind = Piece::Seam;
        }
        else if (c == '\\' && at + 1 < end)
        {
            char order = s[at + 1];
            length = 2;
            kind = order == 'n' || order == 'l' || order == 'p' ? Piece::Break : Piece::Other;
        }
        else if (c == '{')
        {
            while (at + length < end && s[at + length] != '}' && s[at + length] != '"')
                length++;
            if (at + length < end && s[at + length] == '}')
                length++;
            kind = Piece::Braces;
        }
        else if (c == ' ')
        {
            kind = Piece::Space;
        }
        else
        {
            length = LetterAt(s, at, end);
            if (IsLetter(std::string(s + at, length)))
                kind = Piece::Letter;
        }
        Piece piece = { kind, std::string(s + at, length) };
        out.push_back(piece);
        at += length;
    }
    return end;
}

typedef std::map<std::string, std::vector<Word> > Table;

// Por qué se busca lo que hay en un sitio de un texto: si es una letra, por la palabra entera.
static std::string Key(const Pieces& text, std::size_t at)
{
    std::string key = text[at].text;
    if (text[at].kind == Piece::Letter)
    {
        for (at++; at < text.size() && text[at].kind == Piece::Letter; at++)
            key += text[at].text;
    }
    return key;
}

// Lo mismo de una de la lista, sin partirla en trozos si empieza por una letra.
static std::string Key(const std::string& line)
{
    std::size_t at = 0;
    while (at < line.length())
    {
        std::size_t length = LetterAt(line.data(), at, line.length());
        if (!IsLetter(line.substr(at, length)))
            break;
        at += length;
    }
    if (at > 0)
        return line.substr(0, at);
    Pieces pieces;
    Cut(line.data(), 0, line.length(), false, pieces);
    return pieces.empty() || pieces[0].kind == Piece::Space ? std::string() : pieces[0].text;
}

static void Ready(Word& word)
{
    if (!word.from.empty())
        return;
    Pieces pieces;
    Cut(word.line.data(), 0, word.line.length(), false, pieces);
    word.from.push_back(Pieces());
    for (std::size_t i = 0; i < pieces.size(); i++)
    {
        if (pieces[i].kind == Piece::Space)
            word.from.push_back(Pieces());
        else
            word.from.back().push_back(pieces[i]);
    }
}

// La lista, por la primera palabra de cada una. Las más largas, primero.
static Table& Words()
{
    static Table table;
    static bool read = false;
    if (read)
        return table;
    read = true;
    std::FILE *file = std::fopen("forge/palabras.txt", "rb");
    if (file == NULL)
        return table;
    std::string all;
    char buffer[4096];
    std::size_t count;
    while ((count = std::fread(buffer, 1, sizeof buffer, file)) != 0)
        all.append(buffer, count);
    std::fclose(file);
    std::size_t at = 0;
    while (at < all.length())
    {
        std::size_t end = all.find('\n', at);
        if (end == std::string::npos)
            end = all.length();
        std::string line = all.substr(at, end - at);
        at = end + 1;
        std::size_t tab = line.find('\t');
        if (line[0] == '#' || tab == std::string::npos)
            continue;
        Word word;
        word.alone = line[0] == '~';
        word.line = line.substr(word.alone, tab - word.alone);
        word.to = line.substr(tab + 1);
        word.needs = word.sets = word.tied = 0;
        tab = word.to.find('\t');
        if (tab != std::string::npos)
        {
            std::sscanf(word.to.c_str() + tab + 1, "%d>%d!%d", &word.needs, &word.sets, &word.tied);
            word.to.erase(tab);
        }
        word.page = word.to.find('\\') != std::string::npos;
        // Las dos listas están ordenadas ya: de más a menos letras.
        std::string key = Key(word.line);
        if (!key.empty())
            table[key].push_back(word);
    }
    return table;
}

// Lo que hay entre dos palabras: un espacio, un cambio de línea o los dos, y puede que una costura.
struct Gap
{
    std::string order;
    std::string seams;
};

static std::size_t ReadGap(const Pieces& text, std::size_t at, Gap& gap)
{
    bool any = false;
    for (; at < text.size(); at++)
    {
        const Piece& p = text[at];
        if (p.kind == Piece::Seam)
            gap.seams += p.text;
        else if (p.kind == Piece::Break && gap.order.empty())
            gap.order = p.text;
        else if (p.kind != Piece::Space)
            break;
        any = any || p.kind != Piece::Seam;
    }
    return any ? at : 0;
}

// Lo de antes de un sitio, sin contar las costuras.
static const Piece *Before(const Pieces& text, std::size_t at)
{
    while (at > 0 && text[at - 1].kind == Piece::Seam)
        at--;
    return at > 0 ? &text[at - 1] : NULL;
}

static bool Alone(const Pieces& text, std::size_t at)
{
    const Piece *before = Before(text, at);
    if (before == NULL || (before->kind != Piece::Space && before->kind != Piece::Break))
        return true;
    while (at > 0 && (text[at - 1].kind == Piece::Space || text[at - 1].kind == Piece::Break || text[at - 1].kind == Piece::Seam))
        at--;
    const Piece *first = NULL;
    for (; at > 0 && text[at - 1].kind == Piece::Letter; at--)
        first = &text[at - 1];
    return first == NULL || !IsCapital(first->text);
}

// Dónde acaba la palabra si está en ese sitio del texto, o 0.
static std::size_t Fits(const Word& word, const Pieces& text, std::size_t at, std::vector<Gap>& gaps)
{
    std::size_t start = at;
    gaps.clear();
    for (std::size_t w = 0; w < word.from.size(); w++)
    {
        if (w > 0)
        {
            Gap gap;
            at = ReadGap(text, at, gap);
            if (at == 0)
                return 0;
            gaps.push_back(gap);
        }
        const Pieces& letters = word.from[w];
        for (std::size_t i = 0; i < letters.size(); i++, at++)
        {
            if (at >= text.size() || text[at].text != letters[i].text)
                return 0;
        }
    }
    std::size_t after = at;
    while (after < text.size() && text[after].kind == Piece::Seam)
        after++;
    if (text[at - 1].kind == Piece::Letter && after < text.size() && text[after].kind == Piece::Letter)
        return 0;
    if (word.page)
    {
        // Dentro de otro más largo se dice, pero no se parte así.
        const Piece *before = Before(text, start);
        if (before != NULL && before->text != "\\p")
            return 0;
        if (after < text.size() && text[after].text != "\\p" && text[after].text != "$")
            return 0;
        for (std::size_t i = 0; i < gaps.size(); i++)
        {
            if (gaps[i].order == "\\p")
                return 0;
        }
    }
    return word.alone && !Alone(text, start) ? 0 : at;
}

// Un cambio de línea que se queda sin sitio dentro de la palabra va al primer espacio que haya después. Si la línea
// se acaba antes, sobra, y el que la acaba ocupa su lugar.
static void Move(Pieces& text, std::size_t at, const std::string& order)
{
    for (; at < text.size(); at++)
    {
        Piece& p = text[at];
        if (p.kind == Piece::Space)
        {
            p.kind = Piece::Break;
            p.text = order;
            return;
        }
        if (p.kind == Piece::Break)
        {
            if (order == "\\n" && p.text == "\\l")
                p.text = order;
            return;
        }
    }
}

static void Put(std::string& out, const Word& word, const std::vector<Gap>& gaps, Pieces& text, std::size_t after)
{
    std::string seams;
    std::vector<std::string> orders;
    for (std::size_t i = 0; i < gaps.size(); i++)
    {
        seams += gaps[i].seams;
        orders.push_back(gaps[i].order);
    }
    if (word.page)
    {
        out += word.to + seams;
        return;
    }
    std::size_t room = 0;
    for (std::size_t i = 0; i < word.to.length(); i++)
        room += word.to[i] == ' ';
    // Con menos huecos que antes, los que se van primero son los espacios.
    for (std::size_t i = 0; i < orders.size() && orders.size() > room;)
    {
        if (orders[i].empty())
            orders.erase(orders.begin() + i);
        else
            i++;
    }
    std::size_t gap = 0;
    for (std::size_t i = 0; i < word.to.length(); i++)
    {
        if (word.to[i] != ' ')
        {
            out += word.to[i];
            continue;
        }
        out += gap < orders.size() && !orders[gap].empty() ? orders[gap] : " ";
        gap++;
    }
    out += seams;
    for (; gap < orders.size(); gap++)
        Move(text, after, orders[gap]);
}

// Dónde está la palabra siguiente a una que acaba ahí, y qué sitio es. Con 0, ninguno.
struct Next
{
    int place;
    std::size_t at;
};

static Next After(const Pieces& text, std::size_t end, int sets)
{
    Next next = { 0, 0 };
    Gap gap;
    if (sets != 0)
        next.at = ReadGap(text, end, gap);
    if (next.at != 0)
        next.place = sets;
    return next;
}

// El sitio que queda detrás de una palabra, si delante había otra.
static int Sets(const Word& word, int before)
{
    if (word.sets != BACK)
        return word.sets;
    int place = before == 0 ? 0 : (before - 1) % PLACES;
    return place < 2 ? 0 : place % 2 == 0 ? before : before - 1;
}

static bool GoesOn(const Pieces& text, std::size_t end, int sets, int tied);

// La de la lista que hay en ese sitio del texto: la primera que vale. En `end`, dónde acaba.
static const Word *Find(const Pieces& text, std::size_t at, const Next& next, std::size_t& end, std::vector<Gap>& gaps)
{
    if (at >= text.size())
        return NULL;
    // En mitad de una palabra no empieza ninguna de la lista.
    const Piece *before = Before(text, at);
    if (text[at].kind == Piece::Letter && before != NULL && before->kind == Piece::Letter)
        return NULL;
    Table::iterator found = Words().find(Key(text, at));
    if (found == Words().end())
        return NULL;
    for (std::size_t i = 0; i < found->second.size(); i++)
    {
        Word& word = found->second[i];
        if (word.needs != 0 && (word.needs != next.place || at != next.at))
            continue;
        Ready(word);
        end = Fits(word, text, at, gaps);
        if (end != 0 && (word.tied == 0 || GoesOn(text, end, word.sets, word.tied)))
            return &word;
    }
    return NULL;
}

// Si lo que hay detrás es una de las palabras con las que va, u otra que también va con ellas.
static bool GoesOn(const Pieces& text, std::size_t end, int sets, int tied)
{
    Next next = After(text, end, sets);
    if (next.place == 0)
        return false;
    std::vector<Gap> gaps;
    const Word *word = Find(text, next.at, next, end, gaps);
    if (word == NULL || word->sets == 0)
        return false;
    if (word->tied == 0)
        return (word->sets - 1) / PLACES == (sets - 1) / PLACES;
    return word->sets == sets && (word->tied < tied || word->tied == 1);
}

static void Change(Pieces& text, std::string& out)
{
    std::vector<Gap> gaps;
    Next next = { 0, 0 };
    for (std::size_t at = 0; at < text.size();)
    {
        std::size_t end = 0;
        const Word *word = Find(text, at, next, end, gaps);
        if (word != NULL)
        {
            Put(out, *word, gaps, text, end);
            next = After(text, end, Sets(*word, next.at == at ? next.place : 0));
            at = end;
        }
        else
        {
            out += text[at].text;
            at++;
        }
    }
}

static bool IsName(char c)
{
    return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '_';
}

// Si en ese sitio empieza un texto del juego, dónde está su primera letra. Si no, 0.
static std::size_t TextAt(const char *s, std::size_t at, std::size_t end, bool& isAsm)
{
    static const char *const kinds[] = { ".string", "__", "_", "COMPOUND_STRING" };
    if (at > 0 && IsName(s[at - 1]))
        return 0;
    for (int k = 0; k < 4; k++)
    {
        std::size_t length = std::strlen(kinds[k]);
        if (at + length >= end || std::strncmp(s + at, kinds[k], length) != 0 || IsName(s[at + length]))
            continue;
        std::size_t i = at + length;
        isAsm = k == 0;
        while (i < end && (s[i] == ' ' || s[i] == '\t'))
            i++;
        if (!isAsm)
        {
            if (i >= end || s[i] != '(')
                continue;
            for (i++; i < end && (s[i] == ' ' || s[i] == '\t' || s[i] == '\r' || s[i] == '\n'); i++)
                ;
        }
        if (i < end && s[i] == '"')
            return i + 1;
    }
    return 0;
}

static char *Said(char *buffer, long *size)
{
    if (Words().empty())
        return buffer;
    std::string out;
    std::size_t end = *size, from = 0;
    for (std::size_t at = 0; at < end;)
    {
        bool isAsm = false;
        std::size_t start = buffer[at] == '.' || buffer[at] == '_' || buffer[at] == 'C' ? TextAt(buffer, at, end, isAsm) : 0;
        if (start == 0)
        {
            at++;
            continue;
        }
        Pieces text;
        out.append(buffer + from, start - from);
        at = from = Cut(buffer, start, end, isAsm, text);
        Change(text, out);
    }
    out.append(buffer + from, end - from);
    char *changed = (char *)std::malloc(out.length() + 1);
    if (changed == NULL)
        return buffer;
    std::memcpy(changed, out.c_str(), out.length() + 1);
    std::free(buffer);
    *size = out.length();
    return changed;
}

} // namespace forge
